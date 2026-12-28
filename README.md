# Ponteiro

Remapeamento de botões do mouse no Linux, com atalhos, perfis por aplicativo e macros.

[Versões e downloads](https://github.com/akilinos/ponteiro/releases) · [Como contribuir](CONTRIBUTING.md) · [Licença MIT](LICENSE)

O Ponteiro combina um aplicativo desktop desenvolvido em Rust com um serviço local de entrada. Um mesmo botão lateral pode voltar uma página no navegador e desfazer uma alteração em um editor, conforme o perfil selecionado.

![Mapeamento de botões no Ponteiro](docs/mapeamento.png)

[Perfis](docs/perfis.png) · [Editor de macros](docs/macros.png)

## Recursos

- Remapeamento dos botões extras do mouse para diferentes ações e atalhos.
- Perfis de configuração por aplicativo, com seleção manual ou troca automática quando disponível.
- Macros que combinam ações e intervalos.

## Instalação

Para compilar a partir do código-fonte, utilize uma versão estável recente do Rust, um compilador C e o `pkg-config`. No Debian ou Ubuntu, instale também `build-essential`, `libwayland-dev` e `libxkbcommon-dev`.

```sh
git clone https://github.com/akilinos/ponteiro.git
cd ponteiro
./install.sh
~/.local/bin/ponteiro
```

Se preferir o pacote pré-compilado, consulte [Versões e downloads](https://github.com/akilinos/ponteiro/releases), extraia o arquivo e execute as duas últimas linhas dentro da pasta extraída.

## Primeiros passos

1. Em **Perfis**, selecione um perfil. Em **Mapeamento**, escolha um botão lateral e grave um atalho. Preserve a função do clique principal. Em **Macros**, combine ações e intervalos.
2. Confira as permissões descritas abaixo. Em um terminal, execute `~/.local/bin/ponteirod`. O serviço assume o controle exclusivo do primeiro mouse detectado. Teste o atalho em um documento descartável. Pressione **Ctrl+C** no terminal para liberar o dispositivo.
3. Como alternativa, use **Ajustes → Iniciar serviço** e **Parar serviço**. Mantenha apenas uma instância do serviço em execução.

Para desinstalar, encerre o serviço e execute `./install.sh --uninstall`. As configurações são preservadas.

## Permissões e segurança

É possível explorar o aplicativo sem iniciar o serviço. O remapeamento requer acesso ao dispositivo do mouse em `/dev/input` e a `/dev/uinput`. Prefira permissões específicas por dispositivo, conforme sua distribuição. O acesso amplo aos dispositivos de entrada pode expor teclas digitadas. Não execute o aplicativo nem o serviço como administrador (*root*). O instalador não modifica as permissões dos dispositivos.

Perfis podem executar comandos com as permissões do usuário. Revise configurações recebidas de terceiros e mantenha privado o arquivo `~/.config/ponteiro/config.json` (ou o equivalente definido por `XDG_CONFIG_HOME`).

## Compatibilidade e estado do projeto

No X11, a troca automática de perfis utiliza `xprop`. No Wayland, use a seleção manual de perfil quando o compositor restringir a identificação da janela ativa.

Esta é uma versão preliminar com testes automatizados. A compatibilidade com diferentes dispositivos físicos e ambientes gráficos ainda requer validação. As imagens exibem configurações de exemplo.

## Contribuições

Consulte o [guia de contribuição](CONTRIBUTING.md) para relatar problemas ou enviar melhorias.
