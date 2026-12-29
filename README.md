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
2. Na **Mesa**, clique em **Detectar meu mouse** e escolha um dispositivo da lista. A descoberta só consulta metadados; não captura cliques. Se não houver mouse compatível, ainda é possível editar perfis e macros.
3. Clique em **Abrir controle da sessão**. Confira o nome e o identificador do mouse antes de pressionar **Iniciar remapeamento neste mouse**. Somente quando o estado mudar para **Remapeamento ativo** a captura foi confirmada. Teste num documento descartável e clique em **Funcionou: manter remapeamento** em até 15 segundos. Sem confirmação, o controle retorna automaticamente.
4. Minimize a janela para usar os mapeamentos em segundo plano. Para desativar, use **Parar e liberar mouse** ou feche a janela. Se o dispositivo for desconectado, a sessão termina; outro mouse nunca é selecionado automaticamente.

Não há unidade systemd, bandeja ou início automático neste candidato. Execute a interface `ponteiro` mantendo `ponteirod-sessao-v1` da mesma compilação ao lado dela. Não misture com o serviço de versões anteriores. Se um serviço antigo já estiver ativo, encerre-o antes de usar esta versão.

Para desinstalar, encerre o serviço e execute `./install.sh --uninstall`. As configurações são preservadas.

## Migração de versões antigas

O daemon anterior chamava-se `ponteirod` e podia escolher o primeiro mouse sozinho. O novo **não o remove, não o para e não inicia os dois juntos**. Antes de instalar ou iniciar uma sessão, a verificação recusa o processo, o binário ou a unidade antiga nos locais usuais. A interface ainda pode abrir para editar configurações sem captura.

1. Se você habilitou a unidade antiga, confira `systemctl --user status ponteirod.service`. Para desativá-la por sua decisão, use `systemctl --user disable --now ponteirod.service`. Se a iniciou num terminal, encerre-a nesse terminal.
2. Mova o binário antigo `~/.local/bin/ponteirod`, a unidade antiga e eventuais atalhos de autoinício para uma pasta de backup fora do PATH e dos diretórios de autoinício. Não mova seus perfis nem o seu `config.json`. Se você usou systemd, execute `systemctl --user daemon-reload`.
3. Rode `./ponteirod-sessao-v1 --verificar-migracao` na pasta do pacote. Esse diagnóstico não abre o mouse, não instala nada e retorna zero se não encontrar vestígios nos locais verificados. Um daemon renomeado ou agendador personalizado exige conferência manual. Não volte a iniciar o processo antigo.

## Permissões e segurança

É possível explorar o aplicativo sem iniciar o serviço. O remapeamento requer acesso ao dispositivo do mouse em `/dev/input` e a `/dev/uinput`. Prefira permissões específicas por dispositivo, conforme sua distribuição. O acesso amplo aos dispositivos de entrada pode expor teclas digitadas. Não execute o aplicativo nem o serviço como administrador (*root*). O instalador não modifica as permissões dos dispositivos.

Perfis podem executar comandos com as permissões do usuário. Revise configurações recebidas de terceiros e mantenha privado o arquivo `~/.config/ponteiro/config.json` (ou o equivalente definido por `XDG_CONFIG_HOME`).

## Compatibilidade e estado do projeto

No X11, a troca automática de perfis utiliza `xprop`. No Wayland, use a seleção manual de perfil quando o compositor restringir a identificação da janela ativa.

Esta é uma versão preliminar com testes automatizados. A rolagem vertical remapeada preserva direção e magnitude em testes sintéticos. A entrega dos pares discreto/alta resolução no mesmo quadro de hardware ainda não está validada. A compatibilidade com diferentes dispositivos físicos e ambientes gráficos ainda requer validação. As imagens exibem configurações de exemplo.

## Contribuições

Consulte o [guia de contribuição](CONTRIBUTING.md) para relatar problemas ou enviar melhorias.
