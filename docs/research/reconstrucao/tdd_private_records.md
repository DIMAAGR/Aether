# AET-247 · Um dono para entradas repetidas

**Volume.** `app_components`, `app_documents` e `app_languages` repetiam `binding.checked` e `verify_owner` antes de cada gravação tardia. `Lease::revisit` devolve essa entrada. Continua uma conferência completa por chamada, pelo nome, antes de qualquer recusa de tamanho. Três consumidores reais, sem cache.

**Imagem e Store.** Os dois diretórios fixados eram montados em nove pontos de system_profile e package_cache, e o caminho por digest em seis. `package_cache::{image, store, blob}` são os donos, ao lado de `SYSTEM`, `PRODUCT` e `directory`. Em system_profile, o inventário congelado de R246 test_layout recusaria as funções. Quem lê continua comparando os bytes com o pin.

**Preferências.** As três gravações de display repetiam criação e abertura do diretório. `writable_preferences` faz isso, e a leitura continua sem criar nada. `write_graphics_engine` ficou porque o teste inline congelado a usa.

**Zoom.** `ZOOM_LEVELS` existia no produto e na linguagem da CLI. Validação e completion usam a do produto.

**Descartadas.** Uma leitura opcional comum pertence a `platforms::private_files`, ver handoff. app_snapshot e system_fonts mantêm suas montagens congeladas ou o caminho em vez do diretório.

| Controle | Red | Green |
|---|---|---|
| R247-PRV1 test_late_writes | 101701.xcPF9StY, estrutural | 101832.0tcuZeeX, 101902.il2YN5hP |
| R247-PRV2 test_preferences | 101701.iya2UClT, estrutural | 101819.dJevBEIf, 101902.kqiY1Omw |
| R247-PRV3 test_image | 101701.sL9DXIX1, estrutural | 101902.FYUdzRGE |
| R247-PRV4 test_zoom_levels | 102033.LaNU6w5h, estrutural | 102033.F6V5J6j7 |

Montagens de system_split, apex_cost e permissions_cost receberam as funções transferidas, sem mudar oráculos. **Limites.** Sem cargo nem medição. **Reversão.** Recolocar cada corpo no consumidor.
