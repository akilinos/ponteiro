# Ponteiro

[English](README.md) · [Versões](https://github.com/akilinos/ponteiro/releases) · [MIT](LICENSE)

Configure os botões do mouse no Linux. O mesmo botão lateral pode voltar uma página no navegador e desfazer uma alteração no editor. A interface em português permite criar perfis, gravar atalhos e combinar ações com pausas.

![Mapeamento de botões](docs/mapeamento.png)

[Perfis](docs/perfis.png) · [Macros](docs/macros.png)

## Instalação

Para compilar, use Rust estável recente, compilador C e pkg-config. No Debian ou Ubuntu, instale build-essential, pkg-config, libwayland-dev e libxkbcommon-dev. Se baixou o pacote pré-compilado, extraia e execute só as duas últimas linhas dentro da pasta.

```sh
git clone https://github.com/akilinos/ponteiro.git
cd ponteiro
./install.sh
~/.local/bin/ponteiro
```

1. Entre em **Perfis** e escolha um perfil. Em **Mapeamento**, selecione um botão lateral e grave um atalho. Preserve o clique principal. Em **Macros**, combine ações e pausas.
2. Confira as permissões abaixo. Execute `~/.local/bin/ponteirod` em um terminal. O serviço assume o controle exclusivo do primeiro mouse detectado. Teste em um documento descartável. Pressione Ctrl+C no terminal para liberar o mouse.
3. Também dá para usar **Ajustes → Iniciar serviço** e **Parar serviço**. Execute apenas uma instância. Para desinstalar, pare o serviço e rode `./install.sh --uninstall`. As configurações são preservadas.

## Cuidados e limites

Você pode explorar a interface com o serviço desligado. O remapeamento exige acesso ao dispositivo do mouse em `/dev/input` e a `/dev/uinput`. Prefira permissões específicas por dispositivo conforme sua distribuição. Acesso amplo ao grupo input pode expor digitação. Nunca execute como root. O instalador não altera permissões de dispositivos.

Perfis podem executar comandos com as permissões do usuário. Revise qualquer configuração recebida e mantenha privado o arquivo `~/.config/ponteiro/config.json` ou o equivalente em XDG_CONFIG_HOME.

A troca automática usa xprop no X11. No Wayland, selecione o perfil manualmente se o compositor restringir a detecção da janela ativa. Esta versão preliminar tem testes automatizados e ainda precisa de validação com hardware real. As imagens mostram configurações de exemplo.
