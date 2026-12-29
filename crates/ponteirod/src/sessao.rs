//! Controle privado entre o serviço e a janela que o criou. Não usa PID persistido.
use std::io::Read;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
pub enum Fim {
    Fechada,
    Expirada,
}

/// O primeiro byte M confirma a experiência. Fechamento do canal antes ou depois
/// disso encerra a sessão. A ausência de confirmação nunca mantém o grab.
pub fn supervisionar(mut entrada: impl Read + Send + 'static, prazo: Duration) -> Fim {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut sinal = [0];
        if entrada.read_exact(&mut sinal).is_ok() && sinal == [b'M'] && tx.send(()).is_ok() {
            // EOF, erro ou segundo comando: sempre parar.
            let _ = entrada.read_exact(&mut sinal);
        }
    });
    match rx.recv_timeout(prazo) {
        Ok(()) => {
            let _ = rx.recv();
            Fim::Fechada
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Fim::Fechada,
        Err(mpsc::RecvTimeoutError::Timeout) => Fim::Expirada,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    #[test]
    fn falha_da_janela_libera_antes_da_confirmacao() {
        let (a, b) = UnixStream::pair().unwrap();
        drop(b);
        assert_eq!(supervisionar(a, Duration::from_secs(2)), Fim::Fechada);
    }
    #[test]
    fn falta_de_confirmacao_devolve_controle() {
        let (a, _aberto) = UnixStream::pair().unwrap();
        assert_eq!(supervisionar(a, Duration::from_millis(15)), Fim::Expirada);
    }
    #[test]
    fn confirmar_mantem_ate_a_janela_fechar() {
        let (a, mut b) = UnixStream::pair().unwrap();
        b.write_all(b"M").unwrap();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            tx.send(supervisionar(a, Duration::from_secs(2))).unwrap();
        });
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(40)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        drop(b);
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)), Ok(Fim::Fechada));
    }
}
