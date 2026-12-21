# AET-132 — Caminho de abertura de aether run

**Marco de aceite** · [M10](../docs/roadmap/roadmap.md#provas-incrementais)

[Critérios de aceite](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Integrar [cliente sem ART auxiliar](135-cliente.md) e [invalidação por geração](141-reuso.md). A AET-130 consome esses resultados.

[Medições de referência](evidencias/043/README.md) · A consulta de identidade mantém validação por aquisição. Comparar separadamente a CLI instrumentada e o laboratório com controles adicionais.

**Estado** — Em andamento. Primeiro recorte medido em 16/12/2026. Vinculado a [AET-125](125-qgk-servicos-sob-demanda.md), [AET-130](130-consolidacao-qgk.md) e [AET-032](032-superficie-2d-macos.md). O perfil visual continua restrito às quatro fixtures assinadas. A AET-062 governa admissão de terceiros.

[Fechamento e redimensionamento antes do primeiro quadro](evidencias/118/primeiro-quadro.md) · AET-032, AET-033 e AET-132.

[Mapa de execução do Counter](../docs/research/counter_execution_board.html) · [SVG](../docs/research/counter_execution_map.svg). Investigação da revisão 00fda47 com o traço ddb154de53: 7,822 s até spawn do APK e 2,833 s até Metal. O percurso de dois cliques está mapeado por inspeção, sem latência individual medida. Não fecha critérios de aceite nem substitui regressão.

## Uso e retenção

No checkout provisionado, compilar com `cargo build --release --locked --features keystore`. O executável precisa da janela produzida em OUT_DIR pelo mesmo build. Esse arranjo ainda não é um pacote distribuível.

```sh
./target/release/aether run counter
./target/release/aether run counter -l
./target/release/aether run counter -l --only err
./target/release/aether run -l -e counter
./target/release/aether run counter -l --only warn,policy
./target/release/aether run counter -l --only err,warn,policys --hold 4
```

- Sem opção, a CLI não liga o journal de ativação, amostras Mach ou saída de diagnóstico persistente. A falha continua retornando erro ao chamador. Ainda há I/O temporário no diretório privado da sessão. O supervisor precisa dos transcripts para validar serviços, autorização, sequência de callbacks e revogação. A limpeza roda ao sair do contexto, inclusive em exceção. Uma morte abrupta do supervisor pode deixar material temporário. Não há garantia de zero escrita.
- Com `-l`, preservar a evidência integral por fase, inclusive activation.jsonl. O diretório é impresso na abertura. O modo completo pode ocupar centenas de MiB por sessão, incluindo projeções APFS. Os perfis de teste continuam gravando evidência integral.
- Com filtro, ler os registros ao final da fase, imprimir as linhas escolhidas em stderr e conservar apenas filtered.log por fase. Android E/F e erros reconhecidos do host entram em err, W e avisos em warn. As mensagens de decisão do avaliador SELinux entram em policy. Aceitam-se também error, warning, policies e policys. Uma linha de stack trace do Android pode repetir a severidade. A classificação de texto nativo é limitada e o modo filtrado não substitui a evidência integral. Erros fatais da CLI continuam visíveis. Use vírgulas sem espaços ou uma lista entre aspas. `-o` não está implementado.
- O modo filtrado não habilita coleta Mach. As linhas são publicadas depois que os produtores encerram, sem interferir na leitura dos canais do supervisor. Os dumps são privados do usuário e não devem ser publicados automaticamente.

## Inventário de operações

O inventário cobre o grafo de processos e as etapas do supervisor para as fixtures. Não é um censo de toda função ou syscall do AOSP. Cada linha indica a frequência mínima conhecida ou proposta e as restrições de reuso.

| Operação e dono | Frequência | Decisão e lacuna |
|---|---|---|
| Rust da CLI, adaptadores Bionic, custódia CryptoKit, janela AppKit e cabeçalho de quadros | Build | build.rs compila a janela. A abertura compara o artefato com os bytes incorporados. Os workers entram por __hosted no mesmo executável, sem despachar a suíte ou compilar. |
| ELF, JARs, APEX, framework e política de referência, classes de instalação | Build | Preservar artefatos fixados. A projeção validada em cada ambiente ainda tem dependências no checkout. |
| Origem por caminho, arquivo regular, limite, digest e publicação privada | Instalação | O caminho cria volume descartável com nova geração. A limpeza valida dispositivo e inode. Nome ou package ID reutiliza instalação explícita sem busca em outros lotes. |
| Assinatura SDK, certificado, conteúdo ZIP e base original | Instalação | No perfil visual hospedado, uma verificação SDK na instalação. Nas preparações, o QuickCore verifica o código instalado e entrega um registro somente de leitura. LAB conserva o controle independente. [Medição](125-qgk-servicos-sob-demanda.md#uma-verificação-de-assinatura-por-instalação-visual). Reusar somente com prova vinculada ao digest exato, assinatura e cadeia, versão da política, validador e base. Invalidar em mudança ou revogação. Não aceitar hash fornecido pelo usuário, mtime ou cache gravável como autorização. |
| PackageInstaller, varredura inicial, selos, criação de chaves, estabilização de settings_secure | Instalação | Uma instalação e até três preparações legítimas. Cada preparação verifica identidade e persistência. Abertura já instalada não reinstala. Persistir estabilidade requer evidência de commit do escritor. |
| Reserva exclusiva, volume e diretório fixados, identidade e canal de admissão do Core | Aplicativo | Revalidar a cada aquisição, inclusive em cache hit. Não emprestar concessões entre sessões. |
| Supervisor Python isolado, clone APFS privado, áreas de propriedade, montagens, inventário e projeções de recursos | Inicialização do ambiente | Separar arquivos imutáveis dos mutáveis antes de considerar snapshot compartilhável. A raiz ainda é target/differential por compatibilidade com a instalação existente. |
| Autoridade Binder, política libsepol, Service Manager, publicação e retirada de servicemanager.ready | Inicialização do ambiente | Ler a propriedade real. A escrita continua restrita. O supervisor observa a publicação com prazo, ainda há polling. Migrar para notificação da autoridade. |
| installd, vold, netd, lmkd, health, provedor APEX e SystemServer | Inicialização do ambiente | Presentes no perfil atual. Manter política e isolamento. Demonstrar primeiro uso e dependências internas antes de adiar uma capacidade. Não inferir uso pelo APK apenas do registro de um serviço. |
| AudioPolicy lógico, Gatekeeper e Keystore | Inicialização do ambiente | Adquiridos conforme a sequência real do framework. Sem ativar dispositivo físico de áudio. Preservar autoria do desbloqueio e CE. |
| artd e verificação DEX real | Sob demanda | Ativação pelo cliente legítimo na instalação. Na reabertura medida não houve artd. A manutenção sintética e a prova de reativação pertencem ao laboratório. |
| Cliente shell de lançamento, ATMS, AMS, WMS, requisição direta sem HOME, autorização de storage, worker ART e callbacks | Aplicativo | O nome installer no journal inclui o cliente de abertura. Verificar autorização por geração e estado do armazenamento. Não fabricar boot, usuário ou prontidão. |
| Alocador gráfico, ANGLE, apresentação Metal, entrada e foco | Sob demanda | Somente no caminho gráfico admitido. Ainda há criação de processo por capacidade. Não reter superfície, descritor ou foco depois da revogação. |
| Supervisão, retirada da UI e do storage, quitação de referências, parada e coleta dos filhos | Aplicativo | Manter erros de revogação como falhas. A reabertura ganha nova sessão. Nenhum daemon Android introduzido. |
| Telemetria Mach e journal detalhado | Sob demanda | Somente -l completo ou coleta independente de laboratório. |
| Cargo test --no-run, swiftc por abertura, reader, alteração negada de propriedades, requisição incompleta, visibilidade de serviços, intrusos, consultas antes e após morte, manutenção artd e oráculo DEVICE_NONE | Testes | Permanecem no diferencial. A compilação necessária pertence ao build. O runtime conserva a validação de recusas reais e a coleta dos filhos. |
| Canais de observadores sintéticos, rastreio de syscall dos auxiliares e espera de dois segundos por pacote deliberadamente truncado | Desnecessária no run | Removidos do caminho público. A espera concorria com outras etapas. Não atribuir dois segundos de ganho exclusivo. |

[Entrada e reserva](../src/core/app/activity/visual.rs) · [Admissão](../src/core/app/activity.rs) · [Perfil e logs](../src/core/app/activity/hosted.py) · [Sessão compartilhada](../src/core/app/activity/session.py) · [Workers](../src/hosted.rs) · [Diferencial](../tests/differential/binder-domain.py)

A separação é operacional. Ainda se compartilham fontes de M03, adaptadores Python, scripts de política, fixtures e dados do laboratório. O comando público não certifica a distribuição de terceiros nem um bundle App Sandbox para todo APK. A prova de App Sandbox do Activity Probe é independente. Manter a política Binder, permissões de arquivo, autenticação e encerramento, sem ampliar acesso. Nunca usar o diagnóstico como fallback ao falhar a abertura.

## Medição de 16/12

Mac M3 de 8 GB, macOS 27, Rust release com Keystore. Mesmo Counter instalado e quatro segundos de retenção após o primeiro quadro. O tempo externo vem de /usr/bin/time -l com caffeinate. Os tempos abaixo são cumulativos a partir de session.prepare em segundos. A apresentação usa o relógio monotônico de presented=1. Trabalho simultâneo não é somado duas vezes. A soma de preparação da CLI, validação prévia, processos externos e retorno permanece no residual do tempo total.

| Marco | Antes f7f207d | Depois aa5a115 |
|---|---:|---:|
| Autoridade criada | 0,668 | 0,701 |
| Service Manager criado | 1,050 | 0,738 |
| installd criado | 2,234 | 1,186 |
| vold criado | 2,475 | 1,230 |
| SystemServer criado | 3,781 | 1,784 |
| Política de áudio registrada | 13,981 | 9,019 |
| Preparação do lançamento | 17,486 | 11,817 |
| Pedido direto | 19,033 | 13,287 |
| Ambiente admitido | 19,698 | 13,933 |
| Worker do APK criado | 19,770 | 14,009 |
| Primeira apresentação | 23,560 | 18,869 |
| Janela fechada | 28,181 | 24,342 |
| Pedido de encerramento | 28,470 | 24,483 |
| Prontidão retirada | 29,017 | 25,475 |
| Total externo incluindo retenção | 32,16 | 26,35 |
| CPU user + sys | 17,21 + 9,52 | 13,95 + 6,94 |
| RSS máximo reportado em bytes | 278364160 | 300793856 |

O par de referência mostra 4,691 s a menos até o primeiro quadro observado, com aumento no RSS máximo reportado. Entre spawn do APK e quadro houve **aumento** de 3,790 para 4,860 s. Com uma única referência anterior e variação de carga não se pode atribuir o ganho a cada alteração individual. O RSS não representa a soma de memória física dos processos. Lotes evidence-run 083729.Wv5Voycw e 085110.Le3s8Vwk. As outras sessões completas 084255.AKbGOg5l e 084719.c5hfU0mo levaram 24,21 e 26,33 s.

O supervisor registrou 44 filhos antes e 17 depois, todos recolhidos sem kill forçado. Contagem cumulativa dos workers instrumentados, não simultânea e não equivalente ao número total de subprocessos externos. Em seis auxiliares medidos imediatamente antes de parar (alocador, manager, health, lmkd, netd e autoridade), 41 para 34 threads e 24,3 para 23,5 MiB de footprint parcial. A amostra de ps 085256.zx2vd3Um depois do último fechamento encontrou zero workers, janelas, autoridades de política e provedores ANGLE do checkout. Nenhum custo de CPU ou memória residual desses processos. Não inclui cache do SO. Um pool quente manteria custo recorrente ainda não medido. Comparar futuramente retenção limitada de recursos imutáveis e dormência, sem manter Android inteiro para ocultar startup.

Hello temporário 084846.s5G4Sekg, 136,52 s externos. Sessão da instalação 37,333 s, preparações 18,827 / 23,239 / 23,377 s e sessão gráfica 27,697 s. Primeiro quadro aos 22,183 s dessa última sessão. Cada geração terminou e o volume temporário foi removido. O maior multiplicador observado foi repetir a preparação completa para estabilizar o usuário.

Amostra final intercalada de Counter com -l 26,35 s, sem log 22,27 s, somente erros 27,71 s, sem log 24,84 s. Todos passaram, respectivamente 085110.Le3s8Vwk, 085136.fkbZm2Cf, 085159.TdULNDWd e 085226.hGbZsABL. Na bateria inicial a combinação err,warn,policys retornou 4644 linhas de erro, 520 avisos e 302 decisões. Uma execução sem log falhou com Visual preview input revoked (084821.uegrkGQF), sem prova suficiente para atribuir a causa ou declará-la resolvida. Preservar diagnóstico terminal limitado e repetir sob estresse. Não inferir ganho causal do logger a partir desta amostra.

## Pendências de aceite

- Resolver a revogação intermitente sem ignorar EOF, morte de produtor ou entrada parcial.
- Extrair os últimos adaptadores e dados compartilhados do diretório de testes. Substituir leituras de transcript por sinais estruturados para eliminar I/O temporário dispensável.
- Medir as operações ainda agrupadas, isolar custo da validação e demonstrar a invalidação dos caches. Repetir os pares sob carga controlada e medir consumo prolongado em repouso.
- Prosseguir com granularidade dos serviços e comparação de arquiteturas da AET-125/130. Manter a distinção entre inicialização fria, reinstalação temporária e reabertura.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 3/9 concluídas.

- [x] S1. Inventário de operações do grafo de processos e do supervisor.
- [x] S2. Primeira medição do recorte (16/12) e regressão no mesmo checkout.
- [x] S3. Prazo de attach sob carga medido (1d7db73fab).
- [ ] S4. Resolver a revogação intermitente sem ignorar EOF, morte de produtor ou entrada parcial.
- [ ] S5. Extrair os últimos adaptadores e dados compartilhados do diretório de testes. Trocar leituras de transcript por sinais estruturados.
- [ ] S6. Medir as operações ainda agrupadas, isolar o custo da validação e demonstrar a invalidação dos caches.
- [ ] S7. Repetir os pares sob carga controlada e medir o consumo prolongado em repouso.
- [ ] S8. Granularidade dos serviços e comparação de arquiteturas (AET-125/130), distinguindo frio, reinstalação temporária e reabertura.
- [ ] S9. Retirar da CLI os controles de laboratório ainda presentes.

## Regressão no mesmo checkout

- 085302.G0oq2hKn · identidade visual e supervisão 9/9. 085306.iVFDQvhA · CLI com Keystore 2/2. 085333.RVlUXLYu · Clippy com todos os alvos e Keystore aprovado. [Perfil e classificação](../tests/differential/hosted_launch_test.py) 3/3.
- Lote 8108e9d419 · Input, Hello, Counter e Layout 4/4 no laboratório instrumentado. Os ensaios públicos de Counter e Hello acima usaram a entrada distinta de run.
- Lote a0602325c0 · local, sandbox e baseline 24/24. Biblioteca com Keystore 336 aprovados e um ignorado. App Sandbox do Activity Probe com 42 filhos recolhidos, cinco recusas, seis controles de revogação e zero SIGKILL. M00 com 397 testes Rust aprovados, além das verificações de fixtures e ferramentas. Não confundir essas provas com aceite integral do M06.

### Prazo de attach sob carga · 16/12/2026

No lote 1d7db73fab, a CLI pública lançou o Counter pelo pacote instalado. No relógio do SystemServer, o AMS registrou início às 15:28:39.532, ausência de attach às 15:28:49.591 e entrada tardia no tratamento Binder às 15:28:51.256. No processo do APK, com fuso local UTC−3, o primeiro registro ART chegou às 12:28:44.553, a inspeção de framework.jar às 12:28:47.862 e ActivityThread.main às 12:28:50.800. Intervalos de log delimitam trabalho e espera juntos. A cobrança de CPU exclusiva depende de amostras adicionais.

A sequência de remoção pelo AMS consultou android.os.Process.getRss e sendSignalQuiet sem implementação JNI disponível. O supervisor devolveu erro 5 e retirou a sessão. Preservar a falha no histórico mesmo passando uma abertura posterior. Na campanha com AET-043, reproduzir a demora controladamente antes de attach, verificar a retirada pelo supervisor e medir separadamente preparo do processo, carga ELF, ART e registro Binder. Avaliar o contrato upstream com identidade de processo e geração validadas. Um PID convidado nunca autoriza envio arbitrário de sinais no host. Manter o prazo do Android e rejeitar recibos tardios. [Lote](evidencias/118/lote-m06.md)

## Controles de laboratório ainda presentes na CLI

[Quatro sessões públicas](evidencias/135/overlap.jsonl) executaram HeadlessServer.checkFirewall com RUN e DENIED no contexto do servidor e observaram as duas listas de codecs vazias em storageReady. O pedido visual real usa MAIN sob identidade shell. Em session.py:2369–2377 e 4024–4034 a validação ainda exige esses resultados. A regra privada de teste em tests/fixtures/system-server/intent-firewall.xml bloqueia a ação DENIED. Mapear a origem da regra efetivamente carregada e sua integridade antes de separar as sondas.

Separar no build e no lançamento a bateria de intenções sintéticas e a expectativa de inventário vazio. Conservar validação de pacote e UID, acesso ao display, handler de armazenamento e vold, carregamento de política, decisão do firewall real e efeitos independentes de despacho da [AET-134](134-prontidao.md#três-provas-distintas-na-abertura). A opção de log não seleciona política nem laboratório. Exigir que o controle diferencial detecte regra removida e reload incorreto, que a CLI rejeite uma intenção real bloqueada mesmo com retorno externo zero e que o inventário legítimo não vazio não altere o lançamento sem demanda de codec.

### Autoridade e mensagens diagnósticas

A regra privada foi confirmada nos [cinco snapshots](evidencias/139/private-external.jsonl) por igualdade byte a byte de session/data/system/ifw/aether.xml com a fixture e pelo registro de carga A:1 B:0 S:0. A composição passa por session.py:2692 e m03.rs:2373–2395, com O_NOFOLLOW, tamanho e conteúdo fixados antes de publicar o descritor. IntentFirewall.java:124–127,144–181 lê e aplica as regras. Remover a sondagem de duas ações não autoriza remover a política.

LaunchLogs::Off ainda depende de texto interno. A verificação de layout via installd.stdout e a extração do UID de CreateArgs em installd.stderr por activity_uid são usadas em session.py:3103 e 392. Os estados do cliente e do servidor também usam wait_marker, que lê de novo desde o início e espera por kqueue no EOF. A desativação de stdout da CLI não remove esses canais. Antes de dispensar o diagnóstico, transmitir pelo canal privado do proprietário somente o resultado de layout e a criação confirmada para o pacote, UID, flags, volume e geração esperados. Consumir uma vez. Exigir recusa de EOF, truncamento, duplicação, UID divergente, morte do provedor e reuso do recibo. Injetar linhas de sucesso nos logs sem a concessão e exigir recusa. Manter o mesmo contrato em Off, Only e Full.

[Confirmação privada de installd](139-chaves.md#confirmação-privada-de-installd) substituiu essas duas decisões por canal exclusivo na rota gráfica pública. Os outros consumidores de diagnóstico permanecem em revisão.
