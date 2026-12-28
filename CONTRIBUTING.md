# Como contribuir

Contribuições e relatos de problemas são bem-vindos.

## Relatar um problema

Para reproduzir uma falha no remapeamento, informe:

- A distribuição Linux e sua versão.
- O ambiente gráfico e a sessão utilizada (X11 ou Wayland).
- O modelo do mouse e o botão selecionado.
- O comportamento esperado e o resultado observado.
- Os passos necessários para reproduzir o problema.

Antes de publicar, remova nomes de usuário, números de série, títulos de janelas e comandos privados dos registros. Não anexe seu arquivo completo de configuração.

## Enviar uma alteração

Execute os testes antes de abrir uma solicitação de integração (*pull request*):

```sh
cargo test --workspace --locked
```

Inclua um teste de regressão para correções de comportamento. Identifique separadamente os resultados obtidos com dispositivos físicos e aqueles obtidos por eventos simulados.
