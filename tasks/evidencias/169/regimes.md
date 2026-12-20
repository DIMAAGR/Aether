# AET-169 · Seleção experimental em C

19/12/2026, macOS 27 ARM64, Rust 1.100.1, imagem Android 15 r1. Solicitação do mantenedor para expor os três seletores antes do aceite. A autorização permite experimentar e observar falhas. Nenhum resultado deste recorte encerra G2, G11, G12 ou a validação D.

```sh
cargo build --release --locked --features keystore
./target/release/aether run counter --regime systemserver -l
./target/release/aether run counter --regime hybrid -l
./target/release/aether run counter --regime quickcore -l
```

## Build 56 sobre 3dacd5e0

- Sem opção equivale a systemserver. O regime de referência conserva o caminho de execução.
- Hybrid usa o núcleo SystemServer e a periferia já hospedada. O manifesto identifica a disciplina de relógio do host (config.disable_networktime) e a ausência de CameraServiceProxy no produto visual. Ainda compartilha a execução do build de referência, sem nova transferência G11 ou ganho atribuído. Não usar como comparativo de desempenho.
- QuickCore entra antes de provisionar um APK temporário. No instalado mantém a reserva, o lease, o catálogo e a verificação do código. Confere a admissão e constrói o registro de permissões do manifesto da plataforma autenticado. Não abre o adaptador gerenciado. O manifesto é um plano parcial. Com -l imprime a evidência. Falta ligar a instalação ao processo e iniciar o app. Sem queda para SystemServer.

Builds CLI `225100.HJnkloEt` e dashboard `225134.DMaQ3bj7`, versão `225140.tw6Ce0aO`. Seleções em 22:51:40, prefixo local `225140.`. QuickCore com Counter instalado (`ym1UMRJz`) e APK por caminho (`Q38jTF3M`) chegaram à falta do registro de instalação e UID, exit 3. Hybrid e SystemServer com arquivo ausente (`aZOmVMIt`, `pazUUHWO`) chegaram ao erro de arquivo, exit 3. Nome desconhecido (`icNgyYFZ`) recusado no parser, exit 2. Sem boot gráfico. O primeiro Clippy sem keystore encontrou importação condicional (`225150.Jfwjy8vJ`). Após correção, Clippy sem e com keystore passou (`225214.FepybsDz`, `225221.GdzPpVY3`), biblioteca 580 aprovados e seis ignorados (`225229.DNaZcuTu`).

Teste do seletor da CLI `225308.JgEqdtvG` 1/1, dashboard `225343.5lAmjmu4` 29/29 e rustfmt direcionado `225350.9M9UOR4B`. Na etapa D testar aberturas, recusa por autoridade ausente, encerramento e o manifesto contra os processos reais. Nenhum marcador sintético no painel.
