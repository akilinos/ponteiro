//! Contrato local: a configuração mostrada na janela deve ser a mesma que vai
//! controlar a captura. O canal não expõe comandos ou texto privado em argumentos.
use crate::Config;
use std::io::{self, Read, Write};
use std::{fs, path::Path};

const LIMITE: usize = 1_048_576;

fn invalido() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "A configuração não confere. O remapeamento não foi iniciado.",
    )
}

pub fn pacote(cfg: &Config) -> io::Result<Vec<u8>> {
    if cfg.perfil(&cfg.ajustes.perfil_ativo).is_none() {
        return Err(invalido());
    }
    let json = serde_json::to_vec(cfg).map_err(|_| invalido())?;
    if json.len() > LIMITE {
        return Err(invalido());
    }
    let mut frame = Vec::with_capacity(4 + json.len());
    frame.write_all(&(json.len() as u32).to_be_bytes())?;
    frame.extend_from_slice(&json);
    Ok(frame)
}

pub fn receber(mut entrada: impl Read) -> io::Result<Config> {
    let mut n = [0; 4];
    entrada.read_exact(&mut n)?;
    let n = u32::from_be_bytes(n) as usize;
    if !(1..=LIMITE).contains(&n) {
        return Err(invalido());
    }
    let mut json = vec![0; n];
    entrada.read_exact(&mut json)?;
    serde_json::from_slice(&json).map_err(|_| invalido())
}

pub fn conferir(path: &Path, esperada: &Config) -> io::Result<()> {
    let mut json = Vec::new();
    fs::File::open(path)?
        .take((LIMITE * 4 + 1) as u64)
        .read_to_end(&mut json)?;
    if json.len() > LIMITE * 4 {
        return Err(invalido());
    }
    let salva: Config = serde_json::from_slice(&json).map_err(|_| invalido())?;
    if salva == *esperada && salva.perfil(&salva.ajustes.perfil_ativo).is_some() {
        Ok(())
    } else {
        Err(invalido())
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn quadro_de_config_nao_consumiu_confirmacao_posterior() {
        let cfg = crate::config_padrao();
        let mut bytes = pacote(&cfg).unwrap();
        bytes.push(b'M');
        let mut canal = bytes.as_slice();
        assert_eq!(receber(&mut canal).unwrap(), cfg);
        assert_eq!(canal, b"M");
        assert!(receber([255u8; 4].as_slice()).is_err());
    }
    #[test]
    fn nao_substitui_config_ausente_truncada_ou_diferente_da_interface() {
        let d = crate::fixture::dir_temporario("protocolo");
        let p = d.0.join("config.json");
        let esperada = crate::config_padrao();
        assert!(conferir(&p, &esperada).is_err());
        assert!(!p.exists());
        fs::write(&p, "{").unwrap();
        assert!(conferir(&p, &esperada).is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "{");
        let mut outra = esperada.clone();
        outra.ajustes.perfil_ativo = "navegador".into();
        fs::write(&p, serde_json::to_vec(&outra).unwrap()).unwrap();
        assert!(conferir(&p, &esperada).is_err());
        assert!(conferir(&p, &outra).is_ok());
    }
}
