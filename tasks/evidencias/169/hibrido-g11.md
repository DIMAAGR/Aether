# AET-169 · Donos por operação no Hybrid

## Perfil visual administrado e controle G11.2 (G11.1)

Hybrid e SystemServer compartilham a política de produto nas onze linhas B2 revistas. As seis autoridades do núcleo e display, time_detector e time_zone_detector continuam com o SystemServer. A disciplina de relógio cabe ao macOS. O cliente de hora de rede é eliminado e não há provedor de câmera. O classificador depende da política omit_text_classifier, reutilizada diretamente. Nenhuma transferência nova. O provisionamento não recebe a política de uma Activity e o QuickCore continua separado.

SystemServer.java r1 1274, 1456–1462, 1616, 2023, 2183, 2427. CameraServiceProxy.java 126 e 1052. linux/mod.rs seleciona o produto em 414–432, properties/readiness.rs:53–66 e service.rs:74–100 publicam as propriedades. OTA dexopt é uma condição do produto sem linha específica neste recorte. Não eliminar detectores nem transformar serviço ausente em capacidade disponível.

Em D usar python3 tasks/evidencias/169/donos_g11.py DIRETORIO_DA_SESSAO. Compara o PID managed.spawn e os nomes principais, uma geração por oferta, sem inferir autorização, prontidão, uso ou ganho. O modo --observe-only leu os arquivos antigos 34bab36b (Hybrid, PID 34492) e 78765674 (SystemServer, PID 52848) com Fossify. Cada PID tentou os nove nomes previstos para esse perfil e não houve tentativa para media.camera.proxy ou network_time_update_service (132348.97CX4kHX). Sem aprovação dessas sessões. Três testes locais de donos_g11_test.py passaram em 132409.wfaE4mva. Primeiro teste Rust 132214.HhPC4JbS reprovou por esperar dez componentes em vez dos onze enumerados. A contagem foi corrigida após confrontar B2.

20/12/2026 · Etapa C, evidence-run (hora local). Na ordem rustfmt do recorte, cargo test --release --features keystore --lib (710 passaram e doze ignorados), Clippy release all-targets com e sem keystore (-D warnings). Identificadores 132255.t5n05Lws, 132255.CuOTyCac, 132319.Eb5IukZ7 e 132319.StID002P. Saídas zero. Sem boot ou aceite.

## G11.3 · Entrada e canal da janela

20/12 · SystemServer.java r1 1608–1609, 1630 e 1667 constrói, publica e inicia InputManagerService. O canal da janela pertence à autoridade de janela. A consulta de estratégia pertence à fachada [input](operacoes-g10.md) só no QuickCore. B2 com doze componentes no recorte administrado. Nenhuma transferência nova. Prova em D requer os manifestos novos e os PIDs da mesma sessão.

Evidence-run 170240.psPFuC8w formatação, 170240.TlyeUxL6 quatro testes Python. Em 170240.DUUrwKLR o observador recusou 017bf8d9 sem activity.spawn (shell). Em 170314.UI2Af5mI, --observe-only leu as duas sessões antigas já identificadas em G11.1. Uma oferta de input pelo PID 34492 no Hybrid e uma pelo PID 52848 na referência. Sem comparar manifestos antigos nem inferir uso. 170314.brAVG7X5 biblioteca release com keystore 731 aprovados, 17 ignorados, incluindo PID e UID alheios e revogação do display. Clippy all-targets com e sem keystore 170345.0OXFi1dy e 170352.uFNJ3bHC, ambos zero.
