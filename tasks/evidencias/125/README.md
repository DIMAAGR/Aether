# QuickCore, serviços e janelas após M06

[ADR 077](../../../docs/decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação) · [AET-116](../../116-coordenacao-otimizacoes.md) · [AET-119](../../119-substituicao-seletiva-componentes.md) · [AET-125](../../125-qgk-servicos-sob-demanda.md) · [AET-130](../../130-consolidacao-qgk.md)

## Caminho e propriedade

| Operação e dono | Aquisição e prontidão | Compartilhamento, revogação e descarte | Pendência |
|---|---|---|---|
| Pedido gráfico, QuickCore | Volume privado, identidade e hash do APK instalado, canal de uso único antes dos workers | Uma geração por sessão. Fechar descritores em falha. Revalidar recibo, código e escopo antes do worker | Separar execução pública do restante do supervisor de laboratório |
| Pacotes, PM upstream | Leitura da assinatura e componente bloqueado no preflight. Repetir resolução com usuário disponível e conferir UID | Visibilidade por usuário. Identidade divergente deve impedir lançamento. Cache de parsing pertence ao volume validado | Isolar o catálogo e invalidar por código, política e versão sem eliminar a resolução autorizada |
| Armazenamento, vold e StorageManager | Fila do serviço após fase 550, conexão real com vold, reset, desbloqueio e recibos de DE e CE | Revogação retira o worker. Acesso ao volume não basta para abrir CE | O reset ainda atravessa fase 1000. Falta equivalência de autenticação e revogação fora do boot |
| Tarefa, AMS e ATMS | Firewall, fila principal, fase 600, display válido, idle real, Activity autorizada | Identidade do processo, sequência do Zygote e tarefa por sessão. Encerramento supervisionado | Extrair os efeitos da fase e do display padrão sem fabricar estado |
| Foco, autoridade Rust por display | Listener do servidor, pedido e ACK da mesma cena. Supervisão de window ao primeiro envio e inputflinger por operação | Último listener cancela foco. Morte de window revoga entrada. Soltar referência de envio inclusive em erro | WMS decide colocação e tokens. Validar transição, morte e recuperação em pares |
| Quadro, compositor Rust e Metal | Produtor, superfície, camada, geração e buffer válidos | Fila por camada. Recibo da GPU antes da devolução e drenagem na retirada | Evitar conversão redundante quando formato e sincronização permitirem |
| Câmera, produto visual | Sem provedor. Quatro APKs fixados sem permissões. Supervisor publica config.disable_cameraservice antes do servidor | Nenhuma concessão de câmera, área privada da sessão. Retomar referência em sessão nova | Rever em qualquer mudança do conjunto admitido ou introdução de provedor |

## Medições de desenvolvimento

Counter instalado, Android 15 ARM64, Mac Apple Silicon, lançamento público com coleta Binder e janela de três segundos. O intervalo começa em session.prepare e termina no primeiro recibo Metal. Cada linha é uma execução. CPU e wakeups amostram dez workers. Memória e threads correspondem ao maior worker observado. Estes dados não medem o custo total da CLI nem estabelecem ganho estatístico.

| Perfil e medidas | Inventário | Até Metal | CPU amostrada | Wakeups ociosos | MiB | Threads | Recolhidos |
|---|---|---:|---:|---:|---:|---:|---:|
| [Seleção pelo Core](counter-052897132e.jsonl) | [052897132e](inventory-052897132e.jsonl) | 25,123 s | 20,940 s | 23 | 148,44 | 134 | 17/17 |
| [Sem proxy de câmera](counter-aea6ccd072.jsonl) | [aea6ccd072](inventory-aea6ccd072.jsonl) | 13,991 s | 13,530 s | 63 | 128,35 | 132 | 17/17 |
| [Foco por cena](counter-148cd05af7.jsonl) | [148cd05af7](inventory-148cd05af7.jsonl) | 13,755 s | 13,528 s | 66 | 148,05 | 132 | 17/17 |
| [Notificação real do usuário](counter-8fda72748c.jsonl) | [8fda72748c](inventory-8fda72748c.jsonl) | 13,780 s | 13,278 s | 89 | 183,25 | 132 | 17/17 |
| [Despacho pelo Core](counter-da3e217c64.jsonl) | [da3e217c64](inventory-da3e217c64.jsonl) | 14,593 s | 14,274 s | 68 | 140,71 | 132 | 17/17 |

O [ramo upstream](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/java/com/android/server/SystemServer.java#1616) deixou de construir [CameraServiceProxy](https://android.googlesource.com/platform/frameworks/base/+/refs/tags/android-15.0.0_r1/services/core/java/com/android/server/camera/CameraServiceProxy.java). Entre as duas primeiras sessões saíram 1 classe de ciclo de vida (134 → 133), 11 callbacks (1.378 → 1.367) e a oferta media.camera.proxy (182 → 181). A criação custou 7 ms no controle. Os mesmos 13 serviços receberam chamadas diretas do Counter. PhaseActivityManagerReady variou de 4.175 para 406 ms. A carga variou e os tempos inclusivos se sobrepõem. Preservar o lote 9a5726554d como falha de contexto de propriedade.

## Como ler os mapas

[services-r1.jsonl](services-r1.jsonl) cobre 146 classes externas incluindo as raízes observadas e colaboradores selecionados. São 131 em services.jar e 15 em módulos. A classificação inicial propõe conservar 115 upstream, separar 10 via QGK, avaliar 10 no host, migrar 3 seletivamente para Rust e revisar 8 para possível retirada. Desconhecidos permanecem upstream. O proxy foi reclassificado depois da primeira coleta.

O campo dependencies conta instruções de chamada entre essas raízes, agrupando classes internas. São 223 pares dirigidos. O campo sites agrupa chamadas selecionadas por método, incluindo filas, publicação e espera. Há 597 referências de ATMS a WMS e 27 no sentido inverso. O ciclo torna insuficiente substituir só o nome Binder. Os números não indicam frequência em execução. Faltam resolução virtual, JNI, reflexão, acessos a campos, caminhos transitivos e serviços de outros perfis.

Os inventários dinâmicos separam tempos de callbacks por TID, marcadores restantes, ofertas por geração e primeira transação por remetente e código. As linhas referem-se aos logs originais. Ausência de transação direta não exclui uso interno. Os marcadores de thread não enumeram todas as threads. A auditoria de condições em tests/fixtures/aosp-profile/audit/system_server.py complementa os locais de chamada.

Reprodução local com SDK build-tools 36.1.0 e os caminhos da sessão supervisionada, fontes fixadas e artefatos originais.

```sh
python3 tests/differential/service_inventory.py "$SESSION" "$SOURCE/SystemServer.java"
python3 tests/differential/service_edges.py "$ANDROID_HOME/build-tools/36.1.0/dexdump" "$ASSETS/services.jar" tasks/evidencias/125/inventory-052897132e.jsonl "$SESSION"
python3 tests/differential/graphics_profile.py --public "$BATCH"
```

O caso local de inventário inicialmente saía sem executar unittest. Desconsiderar esse resultado em 402e343f70 e ef1c4c8e90. O lote 9f5dfc4c98 confirmou os três testes individualmente. M00, M05 e M06 completos ficam para a consolidação.
