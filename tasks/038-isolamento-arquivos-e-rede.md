# AET-038 — Validar isolamento de arquivos e rede

[Lote integrado do M05](evidencias/030-lote.md) · Recurso interno permitido e negativas de arquivo, link, rede e descritor excluído.

**Estado** — Concluída. Perfil experimental do worker do APK.
**Dependências** — [AET-037](037-perfil-runner-macos.md).

## Entrega

Medir os limites da política de recursos a partir de código ARM64 controlado.

## Critérios de conclusão

- [x] Testar acessos permitidos e negados a arquivos, caminhos indiretos, descritores herdados e rede.
- [x] Registrar resultado por perfil do host e limpar temporários e conexões ao encerrar.

[Referência de escopo](../docs/engineering/validacao.md)

## Controle nativo de 15 dez. 2026

No M3 arm64 Darwin 27, executar `python3 tests/differential/host/resource_profile.py`. O [driver](../tests/differential/host/resource_profile.py) compila a [fixture ARM64](../tests/differential/host/resource_probe.c) via xcrun clang e reutiliza o bundle experimental ad hoc da AET-037. Resultado 200659.dTFG608q, saída zero.

| Operação | Controle | App Sandbox |
| --- | --- | --- |
| Ler recurso do bundle | A | A |
| Ler arquivo externo diretamente e por symlink | A em ambos | EPERM em ambos |
| Conectar ao listener local da prova | sucesso | EPERM |
| Ler pipe entregue e consultar FD excluído | P e EBADF | P e EBADF |

Os descritores são fechados ao sair dos blocos e o diretório é temporário. A prova termina com o processo nativo. O lote integrado repetiu as negativas no worker ART. Sem alegação de distribuição notarizada ou suporte a APKs arbitrários.
