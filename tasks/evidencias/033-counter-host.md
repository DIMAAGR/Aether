# Counter instalado no Aether

Mac M3, macOS 27.0, ART 0004, Android 15 r1, SDK 35. A [tabela assinada](../../tests/fixtures/visual-probes/signed.lock) identifica os quatro APKs do laboratório. Usar o volume provisionado correspondente. A CLI recusa a troca de fixture.

```sh
target/release/aether activity run m06-counter-ba0a56b8ac target/differential/visual-probes/ref-m05-close4/counter.apk --hold 20
```

Sem `--hold`, fechar pela janela. A prévia de um quadro e o controle com a referência do AVD continuam separados. O aplicativo escreve em Canvas. A [Activity](../../tests/fixtures/visual-probes/src/dev/aether/visualprobes/CounterActivity.java) possui o contador. O AppKit desconhece o valor, o botão e a árvore de Views. Não há arquivo de imagem, captura ou vídeo no transporte. Capturas externas da própria janela foram usadas somente para inspeção.

## Cadeia de evidências

- O log installer.stdout identifica o componente admitido. O supervisor confere o processo, a disponibilidade do armazenamento e a conexão privada. A cena usa a identidade do produtor, a visibilidade e o canal. O ponteiro em Q16 passa pelo recorte lógico de 1080 × 2400, pelo foco da autoridade Rust e pela verificação do alvo retomado no ATMS e WMS. O InputDispatcher processa MotionEvent direcionado ao UID. O log managed.stdout registra a conclusão da injeção.
- O log authority.stderr correlaciona camada, número e ID do buffer. O compositor aceita RGBX 1200 × 2667, stride 1200, sem fence de aquisição pendente. Cada fila retém no máximo três alocações. Transações de cache exigem o mesmo produtor, listener e geração. O recibo de apresentação depende de presentedTime positivo. Apenas a conclusão do sucessor libera o buffer anterior ao produtor. O perfil não admite fences assíncronas de produtores GPU.
- Sessão 91f343cecc117b43b2057eb36a68874b, execução 234736.GHrgzRAz. Sem gerador de eventos. A janela passou de Count: 0 para Count: 7 durante os cliques, com 159 quadros apresentados na sessão. O fechamento foi aceito por ATMS. O executor recusou a sessão com código 5 porque a retirada do canal derrubou o WindowAnimator. Este resultado demonstra interação e não aprova o encerramento.

## Apresentação direta e retirada ordenada

O adaptador usa mmap somente leitura sobre a alocação do produtor e MTLBuffer com bytesNoCopy. O Metal lê RGBX e grava o drawable BGRA. O objeto retém o mapeamento até a conclusão do comando. Não há garantia sobre cópias internas do driver. A compilação local do adaptador ocorre em paralelo à inicialização do convidado.

- Sessão 077b778108b6287ea857ebb455bb89df, execução 235123.p2vFPW1h. Com o caminho direto, Count: 0 e Count: 4 observados na janela. Houve 357 apresentações e 34 eventos UP concluídos pelo dispatcher. Fechar durante desenho interrompeu a devolução de buffers e bloqueou o consumidor. O InputDispatcher detectou ANR e o supervisor recusou a sessão.
- Sessão f6dd961b620a371f5aa1f152ccffae18, execução 235424.3jqddIGN, saída 0. AppKit deixou de aceitar novos gestos, cancelou o toque pendente e pediu fechamento pelo canal privado. A janela manteve a apresentação até WMS retirar o canal. Após 55 quadros, PID 7835, ACTION_CANCEL, finish aceito, camada 49 passiva, configuração 29 e região vazia reconhecida pelo listener na atualização 4. Sem morte do WindowAnimator. A retirada observada e a aceitação de finish não demonstram isoladamente onDestroy.

Ainda é preciso correlacionar o ciclo de vida final com a retirada das referências, validar teclado e seleção, variações de escala e foco entre consumidores. Reservar a campanha de estresse, distribuição de latência clique até apresentação e sincronização sob carga para depois da base funcional. A correção de propriedade, sincronização e liberação continua obrigatória no M06.

Regressão da apresentação em 15 dez. 2026. 35 testes Rust de display e cinco controles de identidade aprovados. Bateria 6ac1594751, 25/25 incluindo graphics, sandbox do APK e M00. Registros 235512.XXbjjzgj, 235512.DD5H9sDj e 235536.NJk47cVF.

## Observação do ciclo final da Activity

O worker visual usa Application.ActivityLifecycleCallbacks ao receber o pedido de fechamento. A inscrição termina antes de ATMS receber finish. O observador confere a mesma instância em pausa, parada e destruição com isFinishing. O supervisor rejeita ausência, duplicação ou ordem diferente. O observador pertence ao laboratório e não altera o APK.

- Counter, execução 235800.oDTbWObP, PID 10744, saída 0. Os três callbacks apareceram na ordem esperada antes do encerramento do processo.
- Input, execução 235846.3GtcayXP, PID 11061, saída 0. A janela exibiu Olá 世界 e Notes. Mesma sequência de callbacks. Esta execução não testa digitação.
