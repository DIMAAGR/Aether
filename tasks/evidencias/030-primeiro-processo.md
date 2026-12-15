# Primeiro processo do Activity Probe

Aether local em 15 dez. 2026, revisão 211bccd com alterações de trabalho. Apple Silicon M3, macOS 27, Android 15 ARM64, API 35, páginas de 16 KiB, ART 0004. Fixture assinada com SHA-256 6b9df64ce8e58022776e63863c0fb9346b14afe7104dad0e6a68c90548a46826. Os identificadores remetem ao histórico local em 030-binder-system-server.tsv.

- A referência executou os sete eventos por am e Binder, com assinatura incorreta recusada. Execução 001202.Vj9HjAda.
- A HOME da plataforma exibida em cb8aab95 pertence ao UID 1000. A fase 1000 foi observada em 087a36b7 após o timeout do WindowManager.
- A operação autenticada chegou à preparação CE em 7c94a870. A recuperação automática pediu destruição de dados e foi recusada. O ensaio posterior usou outro volume provisionado.
- Em 02e755e8 e dccd5d9d a shell confirmou o desbloqueio e a resolução do UID 10009. A criação falhou após START 0.
- Em e1e8bfa7 o Android criou o PID 56278. O intervalo observado entre a criação do cliente e a do processo do aplicativo foi de 45.673 ms. O transporte recusou bindApplication. A limpeza solicitou término forçado de 13 dos 37 processos.
- Em 8c95c805 o mapa de fontes chegou ao destinatário. LoadedApk pediu o namespace de ClassLoaderFactory e o servidor solicitou libartservice durante notifyDexLoad. Faltaram os dois registros. O processo chegou ao vínculo e a sessão reprovou.

As amostras com falha preservam diagnóstico e ficam fora da latência de abertura bem-sucedida. A otimização estrutural permanece na AET-125 após o M06.

- Em cdf78f74, o PID 59409 executou a Application original com o recurso compilado e o SDK esperados. Em 058058f9 o canal de eventos avançou até a carga do provedor EGL. Em 8be7c009 a criação da janela chegou à leitura de configurações.
- Em 984059d1, o PID 63042 produziu os quatro primeiros eventos na ordem da referência, incluindo a ação, os dados, o extra e o contexto da Activity. A consulta de overlays falhou depois de resume.
- Em ef56436d, o PID 63658 passou pela consulta de overlays. O SystemServer recusou a entrega de memória em uma resposta Binder de 36 bytes e encerrou. O aviso sobre a associação da RenderThread ao processo também permanece.
- Em 5a67d4fd, o WindowManager criou a camada 54. O HWUI não conseguiu adquirir o display. Em e55ddd43, o canal privado passou a usar a extremidade de socketpair que aceita leitura e escrita. O provedor confirmou duas consultas no Metal. O cliente recebeu EGL_NOT_INITIALIZED e o PID 64477 terminou com sinal 11. A observação de resume ocorreu 48.134 ms após a criação da shell. Houve 12 pedidos de término forçado para 38 processos.
- Em ebcaeec6 o modo de testes headless do Android manteve o requisito de contexto. Em 5c92047a o provedor criou o contexto. Em 48e43893 o PID 66837 obteve a superfície de 1 por 1 e a associação ao contexto ES 2 do Metal. A aquisição de informações do display pelo HWUI falhou em seguida.

## Primeiro ciclo de vida completo

Em 4dce97d4 o PID 68281 do UID 10009 executou application, create, start, resume, pause, stop e destroy com finishing=true. O supervisor observou o PID criado pelo Android. As sete linhas normalizadas passaram em três comparações byte a byte com a fixture e as duas execuções Android, am e Binder. SHA-256 1d1dc471e0e0ed7b60ad8bccbb53ee502060b4f789ef67fcea07b411f8d6a355. Execução 013044.RqZ4uD40 e comparação 013220.qVReTI3S.

O intervalo registrado pelo aplicativo da primeira à última mensagem foi 273 ms. A partir da criação da shell, o supervisor observou a primeira mensagem em 47.809 ms e destroy em 48.066 ms. A sessão reprovou na política de áudio após os callbacks. Doze dos 45 processos tiveram pedido de término forçado durante a limpeza. O perfil usa a política headless oficial de teste e manteve separadas a criação de contexto fora da tela e a rejeição da janela nativa.

Os 278 testes da biblioteca com Keystore passaram. Clippy sem avisos. Execuções 013121.gaRhNz8s e 013128.1M4zEFXX.

## Encerramento supervisionado

As repetições 2b3837f3, a5bf9a3d e 54775d19 coincidiram com os três oráculos. Na penúltima, artd reativado pela manutenção ainda foi encerrado à força. Após esperar a saída por ociosidade e tratar a desconexão do cliente Metal, passaram a parada após destroy em 54775d19, a interrupção durante a abertura em fecd5a46 e a expiração de 1 ms em dbef9279. Cada controle recolheu 49 filhos, com 14 SIGTERM, zero SIGKILL, cinco recusas e seis verificações de revogação. O leitor voltou a observar false. Verificações 014439.sBkQnMZ5, 014304.mW0qCVt6 e 013945.BlOavNrf.

Em 54775d19 o processo do APK nasceu 47.850 ms após a criação da shell e Application foi observada aos 49.183 ms. A retirada de prontidão inclui a manutenção artificial do teste. A chamada de rede passou. Áudio e StorageManagerService reprovaram a sessão. Execução 014304.3qqG256n e comparação 014420.ZoVzfpPu.

## Dez execuções comparadas

Os dez ciclos 4dce97d4, 2b3837f3, a5bf9a3d, 54775d19, f9074f4b, af9129ad, bb0dbb9e, efe5940a, 4f524f48 e 54c71b8c produziram os mesmos sete eventos. As 30 comparações byte a byte passaram em 020013.kO9Pqk3P. A execução 015755.sdUaAqTy terminou com código 1 por 34 chamadas de áudio recusadas. O PID 76762 recebeu o Intent e chegou a destroy em 287 ms a partir da primeira mensagem de Application. O JNI de mídia original carregou. Os verificadores de IVold e INetd passaram. A sessão continuou sem saída de áudio e sem apresentação de pixels.

Na reabertura 54c71b8c, o supervisor observou Application em 45.580 ms a partir de launch.prepare. O processo nasceu em 44.079 ms. Os 1.501 ms seguintes incluíram 1.090 ms de CPU, 79 pageins, dois wakeups por interrupção e zero por ociosidade. A espera de desbloqueio incluiu 41 consultas e o timeout do WindowManager. Medições 015934.cIUjvFpM e 015934.SJRUlWom.

Na composição final do ensaio, os casos normal 54c71b8c, parcial 81076c4f e timeout 488ee4b7 repetiram a retirada dos 49 processos, cinco recusas de acesso e seis verificações de revogação sem SIGKILL. Verificações 015934.yLUkoesX, 020046.6J0WHU0m e 020158.xyspP96g. Cada sessão teve código 1 pelas 34 recusas de áudio. Não há evidência de encerramento automático do último consumidor.

## Regressão da entrega

A baseline M00 passou com código 0 em 020204.u2BLgLW1. Os 283 testes de biblioteca com Keystore e o Clippy sem avisos passaram em 015747.MSsPIisT e 015752.FhixrdgW. Seis testes Python de ordenação, contadores e leitura passaram em 015902.vIdtiH7k e 015902.iMNfPs8p.
