# Hello instalado e prévia de um quadro

15 dez. 2026, Mac M3, macOS 27.0, páginas de 16 KiB, SDK 35, javac 25, D8 36.1.0 e swiftc local. [APKs assinados](../../tests/fixtures/visual-probes/signed.lock) · [controle Android](069-referencia.tsv). O material local do laboratório inclui as assinaturas originais. Um novo APK assinado com outra chave exige nova referência.

## Reprodução no checkout provisionado

1. Compilar com `cargo build --release --locked --features keystore`. Para provisionar os quatro volumes, usar `target/release/aether test visual-install`. A chave é o sufixo hexadecimal de dez posições do diretório m05-suite. Exigir install-hello e prepare-hello aprovados antes de reabrir. Para um volume pronto, reaproveitar os artefatos verificados. O DEX visual é montado por `sh tests/fixtures/framework-probe/build-direct.sh visual`.
2. Nesta máquina, `target/release/aether activity preview m06-hello-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/hello.apk` abre a prévia por até 12 s. Esc ou ⌘W encerra a observação. Executar no Mac com sessão gráfica. A entrada da aplicação e o fechamento da Activity pelo usuário continuam pendentes.
3. Conferir installer.stdout, activity-probe.stdout, authority.stderr, preview.stdout e activation.jsonl na pasta de evidência impressa. A rota separada `test graphics` usa uma captura do AVD para testar o host. Nunca usar essa captura para satisfazer a prova do APK.

## Evidências e limites

- PackageInstaller instalou Hello e Counter no lote ba0a56b8ac. O lote 5a03477127 confirmou a preparação de ambos e a instalação e preparação de Layout. A manutenção ART do Input excedeu o prazo. O lote 230977eed0 aprovou os dois controles, instalação e preparação do Input. As tentativas anteriores com troca do DEX e timeout continuam falhas. Separados os DEX de controle e visual.
- VIEW foi recusado. O pedido MAIN com categoria LAUNCHER resolveu HelloActivity, uid 10009. A categoria declara a entrada do pacote. Nenhuma HOME foi lançada. O worker gráfico separado usa a política local de Canvas do ViewRootImpl. O perfil EGL offscreen não fornece EGLSurface de janela. O APK e o worker headless permanecem intactos.
- Sessões 2c041dd57159e1d5f12637902d55b5c2 e fe1f317304441ad4505977095953510f, saídas 0. Android produziu RGBX 1200 × 2667, stride 1200, quadro 1 sem fence de aquisição. Rust validou camada 49 e produtor. O host recebeu um descritor de leitura de memória compartilhada e copiou os 12.801.600 bytes úteis. SHA-256 idêntico em ambas, `3fd02d24f9c7ea36d4eeb588854ee05c13c31c12a85440e0e2d81166d28d61d6`. O auxiliar AppKit apresentou “Hello, Android!” sem barra de navegação. Fechou a janela e o supervisor recolheu a sessão.
- Segunda execução, janela 18921. Dezesseis capturas da janela com screencapture, 300 × 699. Comparação sRGB via NSBitmapImageRep na região x de 50 a 249 e y de 356 a 383. Nenhum canal diferente da primeira amostra. A tentativa seguinte encontrou a janela fechada. Evidência local 220814.H1KGlFaN. A comparação não mede a saída física do monitor.
- Lote cc2dd8e70c, 25/25 com graphics, local, sandbox e M00. Rust com Keystore teve 321 aprovados e um ignorado. Quatro testes de identidade e recusa de descritor em 220609.qW8xWSiL.

A janela observa uma cópia do primeiro buffer enfileirado. O domínio ainda recusa transações de aplicação fora do recorte e o compositor mantém um quadro pendente por camada. Verificar a política de visibilidade da hierarquia e a geração na apresentação real, ligar callbacks de commit e conclusão ao evento correspondente, propagar fences e retirar a janela por revogação mesmo com o produtor em falha. Provar o segundo frame com entrada real no Counter e descarte independente em duas janelas. Nenhuma aprovação de AET-032, 033, 036, 039 ou 069 decorre desta prévia. A prova dos sete eventos de AET-031 continua separada.

## Retirada da prévia

Sessão 639f5dde58ba013b09185fc4da1c2384, 221350.LBzLaldK. O supervisor recebeu diretamente a concessão de leitura pelo canal da sessão. A espera pelo quadro deixou de consultar o log. O processo da janela passou a ser supervisionado por kqueue durante o envio e a exibição. Morte do produtor, do servidor ou da autoridade e sinal de perda de armazenamento encerram a observação. A execução normal repetiu o hash anterior e registrou janela 18973, revogação, recolhimento do auxiliar e retirada da prontidão. O teste isolado 221345.EEMNmTuF passou cinco métodos, incluindo subcasos de fechamento, retirada do canal de armazenamento, morte de processo e prazo durante escrita bloqueada. A primeira tentativa 221336.bA4wvc8L falhou na gestão de vida da fila Python, corrigida com fechamento explícito. M00 passou novamente no lote 942693d260. Falha injetada com duas janelas Android e revogação por camada ainda precisam de prova integrada.

## Outros produtores e visibilidade da cena

No mesmo Mac, com os APKs da tabela assinada e a configuração anterior, usar `aether activity preview <ambiente> <arquivo>`. O ID do app é compartilhado apenas numericamente. O supervisor verifica o digest e o volume, o Zygote exige a tupla inteira do pacote e a concessão privada do Binder seleciona o produtor. O compositor espera janela visível da cena com opacidade total, pacote, produtor, camada e canal correspondentes. A retirada da camada encerra o canal de observação.

| Pacote e ambiente | Execução local | Primeiro quadro observado |
| --- | --- | --- |
| counter.apk em m06-counter-ba0a56b8ac | 232134.i2AzxwpZ | Count: 0 e botão Increment |
| layout.apk em m06-layout-5a03477127 | 232254.AR6BYtjN | Layout Probe e linhas 1 a 13 |
| input.apk em m06-input-230977eed0 | 232433.x6wVrKaj | Olá 世界 e Notes |

As duas primeiras tentativas do Input foram recusadas. O provedor Android retornava o descritor de geração de DeviceConfig em LIST_config. O transporte aceita essa leitura apenas no perfil visual, mantendo as verificações do provedor e de memória somente leitura. Mutações, outra autoridade e LIST_secure permanecem recusados. Testes de identidade e retirada de camada em 232531.oUeQRkzn. Lote local 232533.zIkTlpyZ, 19/19. O modo de prévia ainda recusou submissões posteriores do Counter com WouldBlock. Nenhuma prova de interação decorre desses resultados.
