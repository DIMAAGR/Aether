# AET-153 / G11.10d — Fronteira do extrator remoto

21/12/2026 · Pós-M06 · investigação e planejamento C. [Extração e decoder](extracao-pacotes.md) · [Referência SoundPool](referencia-soundpool.md). O Android API35 comprovou o comportamento SDK dos sete Ogg e o host macOS27 comprovou os mesmos pacotes/CSD e a decodificação alinhada. O plano abaixo mapeia código AOSP r1, sem prova Binder do Aether, sem serviço publicado e sem decidir M5.

## Fluxo e ownership

`NuMediaExtractor::setDataSource` (r1, 127–146) duplica o FD, constrói FileSource e retém a fonte por instância. FileSource possui a cópia do descritor, normaliza offset/comprimento com fstat (FileSource.cpp:45–82), limita cada leitura relativa ao intervalo e fecha na retirada (85–132). A fonte de passagem de memória é distinta do PCM/decoder.

`MediaExtractorFactory::Create` (43–68) usa a propriedade `media.stagefright.extractremote` com default true. O lookup `media.extractor` retorna o serviço e o pedido `makeExtractor` passa um objeto IDataSource e MIME opcional. InterfaceUtils.cpp:27–37 converte FileSource do processo cliente em RemoteDataSource; o serviço converte o objeto recebido em CallbackDataSource com TinyCacheSource. A implementação da mesma fábrica no serviço escolhe o extrator pelo sniff de formato e retém o plugin. `makeIDataSource`, outro método, recebe FD, offset e comprimento e transfere a posse para um FileSource do serviço. São duas origens distintas do mesmo contrato de leitura. Não supor que um consumidor use a segunda porque forneceu um FD ao SDK.

| Objeto | Dono / vida | Contrato mínimo da fixture |
|---|---|---|
| IMediaExtractorService (AIDL r1, 24–32) | Processo próprio media.extractor, catálogo de plugins coerente. | Criação a partir da fonte do chamador; retorno nulo/erro coerente; aquisição sob demanda antes de criar recurso. Suporte a makeIDataSource apenas quando observado. |
| IDataSource (IDL stub, implementação em IDataSource.cpp:94–140) | No fluxo SDK, cliente possui a fonte e a região IMemory do RemoteDataSource; mutex protege leitura/close. | Tamanho, leitura limitada à janela da fonte, EOF, erros, flags e retirada. RemoteDataSource.h:30–113 aloca buffer fixo e fecha fonte e memória em conjunto. CallbackDataSource.cpp:49–109 lê em blocos limitados, verifica a contagem e copia só o retorno, fecha uma vez. TinyCacheSource é cache local do mesmo objeto, não uma segunda autoridade. |
| IMediaExtractor (IMediaExtractor.cpp:33–164/168–270; RemoteMediaExtractor.cpp:57–86,145–207) | Objeto por criação, possui extrator, fonte, plugin e métricas do cliente. Track retém referência forte ao extrator. | Contagem e metadata de pista, status/formatos CSD, flags, nome, seleção. Nenhuma pista no caso magic4. Mudança de source não reaproveita permissões de objeto anterior. |
| IMediaSource (IMediaSource.cpp:34–210,286–452; RemoteMediaSource.cpp:22–85) | Track único, recebe start/stop/format/readMultiple; grupo de buffers e cache do binder incidem sobre esta fonte. | Pista 0, start/format, batelada de amostras com metadados de timestamp e quantidade de amostras, EOF, seek e stop. `NuMediaExtractor::selectTrack` (381–435) solicita no máximo 64 buffers de áudio por fetch e acrescenta o i32 Vorbis no consumo. |
| Buffer inline ou IMemory (IMediaSource.cpp:127–195,325–445; MediaBuffer.cpp:94–172; MediaBufferGroup.cpp:99–193) | Grupo do produtor, vida por referências local/remota. O cache de índices pertence ao canal de pista e é retirado em stop/morte. | Capacidade, intervalo e metadados conferidos, cache somente da mesma geração, referência de memória válida até consumo e retorno. O r1 escolhe inline ou memória compartilhada conforme tamanho/capacidade; captura ainda necessária para as sete amostras. |

`RemoteMediaExtractor::~RemoteMediaExtractor` (145–173) pode enviar a fonte para uma única thread `mediaCloser` para fechar posteriormente; o track mantém a vida do extrator. O Aether deve vincular a retirada à última referência e cancelamento da geração, impedir nova leitura após close, drenar ou retirar capacidades em morte, e garantir que buffers em voo não fiquem reaproveitáveis por erro de contagem. `MediaBufferGroup` distingue referência local e remota e registra resíduos de cliente morto. Nenhum `readMultiple` deve aprovar pelo código de saída se houver falha fatal. Metadados de mídia não concedem acesso a um dispositivo de áudio.

## Processo, permissões e dependências do Android

`services/mediaextractor/mediaextractor.rc` inicia `mediaextractor` sob `mediaex` com grupos drmrpc/mediadrm. `main_extractorservice.cpp:36–72` configura limite de memória, confinamento do processo e thread pool Binder antes de ofertar serviço. `system/sepolicy/private/service_contexts:320` associa o nome ao tipo mediaextractor_service. O domínio oficial possui callbacks Binder para o app e o SystemServer e pode receber os descritores da sessão, mas tem restrições de abertura direta de dados, execução e rede (private/mediaextractor.te:14–21,54–78). Aether preservará a separação do parser de mídia do domínio do consumidor, com posse do descritor apenas no dono que o abriu ou transferência autenticada pelo broker. Não conceder caminho genérico ao volume, socket externo, dispositivo de áudio ou privilégios de outro serviço para resolver um erro de extração.

O JNI, ART, Binder e NativeWindow atuais continuam com seus próprios contratos. O recorte não precisa carregar MediaCodec no parser de Ogg: NuMediaExtractor devolve pacotes e CSD ao cliente, que decide a aquisição do decoder. O SoundPool exige identificação lógica do player e sessão já mapeada em [G11.10c](identidade-logica.md). `AudioConverter` demonstrado no host fornece o PCM de Vorbis com trimming explícito; a ABI da máquina MediaCodec, ResourceManager e o fluxo AudioTrack ainda não foram executados sobre esse decoder no Aether. A decisão M5 deve comparar manter upstream remoto, adaptar o contrato de extrator, e adaptar decoder no host, sem acoplar previamente os três domínios.

## Matriz do próximo recorte

- Fonte de referência própria por FD limitado, seus dois casos curtos e sete amostras; capturar no ambiente Android gerenciado a aquisição real `media.extractor`, objeto fonte, tipos de buffer, `start/readMultiple/seek/stop` e retirada. A referência SDK já foi executada sem janela; bytes/identidades ainda não foram coletados. A observação deve fixar o mesmo arquivo, clock e geração. Não reproduzir tráfego de outro app.
- Positivos: fonte própria ativa, intervalo e retorno exatos, metadata compatível CSD e timestamps, EOS, seek, ordem, consumo e retorno de créditos, repetição após reset. Negativos: origem/geração diferente, leitura depois de close, arquivo/FD fora do perfil, comprimento inválido, contagem superior à faixa e capacidade, buffer não registrado ou já retirado, estado de pista parado, morte de consumidor/produtor durante leitura e recuperação sem vazamento de referência. Validar de modo local quando possível. Sem execução de APK alheio.
- Comparar código e propriedade dos objetos antes da implementação. Se descrever a única fonte da sessão for suficiente, usar o dono existente da autorização e memória; nenhum registry genérico, nenhum daemon antecipado. Se os Parcels exigirem IMemory e créditos de pista, reusar os contratos Binder e memória já verificados quando expressarem a mesma validade e ownership, com controle negativo de cada concessão. Os limites de tamanho e desempenho devem vir da referência concreta; não transformar o SDK de teste em serviço do produto.
- Separar extração de codec e reprodução. A comparação PCM 7/7 é prova offline. Projetar MediaCodec somente após mapear CSD, timestamps, buffer EOS, reset/flush, erros, orçamento e retirada; ResourceManager e presença de decoder exigem suas próprias evidências. M5 requer decisão do mantenedor conforme tarefa. A M00 fica no encerramento autorizado da campanha.

## Fontes fixadas

Diretório local `target/aet153-extractor-contract-F2aWLX`, tag `android-15.0.0_r1`, projeto `frameworks/av`, política em `system/sepolicy`. Fontes complementares do recorte anterior em `target/aet153-DVxpKJ/build91-assets-v2`. SHA-256 dos pontos centrais:

| Fonte | SHA-256 |
|---|---|
| IMediaExtractorService.aidl | `7c63a7dc109989bd18ca747690a79365c502ca2d42f1629ba9875eb13d61c9c9` |
| IDataSource.cpp | `36ca0065a574311a29552e21ca1c258de71772a0d115f22a0b5f406119bab32e` |
| IMediaExtractor.cpp | `ba3e0d64488c44ad5ddeaf3bb441912370851a2bf4392b770a9f8b09f43122e9` |
| IMediaSource.cpp | `f31053e8d893c5e9db9611fb4ddcd826d1e28c8e07189bb30e0ad00d6aadfcf6` |
| InterfaceUtils.cpp | `e8d0ad06ad15b8c4b5398623fd251a17cfca0e4b807b0a259f9353d9ede1f14e` |
| RemoteDataSource.h | `4a5a368908f5382123672d007c1f51e3fa8683e0e0c9b269c6642c46e1f1efa2` |
| CallbackDataSource.cpp | `e19dc701c75eea70158ea134e965bdb9c5dbca642cb906b1ed0c0073b82c45bd` |
| RemoteMediaExtractor.cpp | `f12794066558914d493c4a8f7b046691bbe498d65519d0450e29b3bd805f06aa` |
| RemoteMediaSource.cpp | `ae53baeae29b8a64b0b250871a4fb3d5f070889a55782d68ca476f7d2055bcf2` |
| MediaBuffer.cpp | `88656ad8b7d02e74b4dd9491ef9ad185a3ca4be35d99629a09caee84e64428f9` |
| MediaBufferGroup.cpp | `22100cca34703f15ee0948ee3c7936a8927f0347c85ef0c7d21649d0af9d1c9a` |
| MediaExtractorService.cpp | `1f974677ed96b79308da6e463a6c74f0f895367f99e571442e00363ffdcb6c1d` |
| FileSource.cpp | `00a8e316efdfcc55bb333aea78d95dc99d76e9a88b508dde81c17b2713957704` |
| main_extractorservice.cpp | `909f82961eb51af11f6901925fd9661dcdc1786a7875273e69c6d38360ac29b8` |
| mediaextractor.rc | `679f6722ee487f9ea335754f74198ff5969e57b163830ccd8fb31ae4401321b4` |
| private/mediaextractor.te | `2bd7c7ca797f2fa88c775ed400791d5b5b450dc00038b7b730a5184bb4b184de` |

A leitura de código não é prova de despacho nem aceitação do serviço. A evolução de IMediaExtractor precisa de uma captura operacional do consumidor e dos formatos de metadata/descritor/memória na autoridade atual.
