# CLI até o Metal · AET-043 e AET-169 G12.2ae

## Build 100

21/12/2026 · 0.13.1+100, PATCH. [Origem das configurações no primeiro run](../062/cli-isolada-e-launcher.md). CLI e dashboard.

## Build 99

21/12/2026 · 0.13.0+99, MINOR. [Pasta e launcher](../062/cli-isolada-e-launcher.md). Preparo no primeiro run autorizado. Distinguir nos benchmarks sessões com e sem volume anterior.

## Build 98

21/12/2026 · 0.12.0+98, MINOR. CLI e dashboard. QuickCore ganha navegação aninhada, avisos nativos e ações web sob gesto. Medição inalterada.

## Build 97

21/12/2026 · 0.11.1+97, PATCH. CLI e dashboard. [G11.18](../169/hibrido-g11.md#g1118--descritores-do-worker-art-sob-launchd-2112) ajusta o limite local de descritores nos processos ART e observa a morte do servidor durante a espera das ofertas. Sem alteração no formato de medição.

## Build 96

21/12/2026 · 0.11.0+96, ADR 078. MINOR porque o Aether Studio e o modelo administrativo compartilhado entram como capacidade nova. A branch `interfaces/studio` se junta à `quickcore/aet-169`. No runtime só mudam o número da versão e a formatação de dois arquivos (`155bc7c6`).

Mac ARM64, perfil de testes. Em ~/.local/share/aether-context-tools/logs/run-20261221- saíram com zero 090633.rcy0i8uJ (dashboard, 28 e 27 testes, 3 ignorados), 090645.G2CYJWO9 (modelo, 69 testes) e 090802.DOdQ2yy7, 090806.YGNJLNdh e 090807.vOV5XM4w (Clippy do dashboard, do modelo e do Studio). O Studio passou em 24 de 24, em quatro processos, sem registro pelo evidence-run.

Depois da integração, em `0a7db960`, perfil release, saíram com zero 090837.6Q4QFym7 (CLI com keystore), 090900.jf8OHncj (dashboard), 090907.TOVQDvbM e 090907.QNK12yzN (versões) e 090959.sxTDeCy8 (Aether Studio.app). O Studio instalado em Aplicativos passou do build 30 para o 96.

A M00 [não foi aprovada](../../161-aether-studio.md#m00-de-21122026), por 20 testes ignorados entre os 796 planejados. O M06 [também não](../../161-aether-studio.md#m06-de-21122026), com 41 de 46 casos aprovados.

## Build 95

21/12/2026 · 0.10.18+95, ADR 078. G11.13i admite o hit buffer real do lite index com vistas de header e dados separadas no mesmo inode pinado, crescimento por página comprovado e recusa de redução enquanto houver vista. AET062 3D mantém a prova da identidade física da instalação parada durante reacquisição. O APK de teste continua inativo.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261221- saíram com zero 000734.hN4vHqSA (6 controles AppSearch), 000815.KMlIdeit (842 unitários, 26 ignorados), 000817.CGYLYLwA e 000829.D44zC6pr (Clippy), 000852.VcEx8sPn (CLI), 000925.5O2ag3my (dashboard), 000927.vdh9Dq4K e 000928.bj1EhoZC (versões), 000928.td3lQZNH (testes CLI), 000929.4ODknh8t (audit). Sem boot ou medição de desempenho.

## Build 94

21/12/2026 · 0.10.17+94, ADR 078. Modal gerenciado liga WindowInfo do WMS à base autenticada, projeta região e transformação, usa recibo Metal e listener original. Bitmap obrigatório do lite lexicon limitado pelo volume e pin. AET-062 biblioteca Java opcional ausente com prova de inventário pinado, sem novo classloader, e modelo puro de Search por componente próprio, sem oferta.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 235726.ggg8edOr (840 unitários, 26 ignorados), 235721.OBgfHjRu, 235722.p10lxNIa (Scene e replay), 235728.y8rBDVUz e 235740.xgnfXTaM (Clippy), 235918.NQGvUDE5 (CLI), 235945.OFB9sYz4 (dashboard), 235947.AsfRgarY e 235948.PWCkQ6z7 (versões), 235948.MrWzedV5 (CLI), 235949.dh3iyOg5 (audit; terminou em 21/12). Sem boot ou medição de desempenho.

## Build 93

20/12/2026 · 0.10.16+93, ADR 078. Janela modal anexada usa frame real da base apresentada após resize e confere a geometria antes da troca de foco. AppSearch limita lite lexicon à VMA e ao crescimento real do arquivo. G11.10c registra IDs e referências CLIENT/SESSION autenticadas no domínio existente. AET-062 3C diagnostica contratos de vínculo e equivalência do registro de permissões sobre instalação parada. Instrumentação audit de resize disponível.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 232822.1TFGGnlu (827 unitários, 25 ignorados), 232945.6X2NM2tn (seis controles áudio), 233011.MskXcyU2 e 233018.ipmg7lMz (Clippy), 233242.3qkRKvHv (instrumentação Python), 233344.0SEeyNli (CLI), 233407.5LPwDmTa (dashboard), 233409.LBtacFEh e 233409.jUCpbsEp (versões), 233410.mFkEF7uu (CLI), 233411.93w6Z8vY (audit). Sem boot ou medição de desempenho.

## Build 92

20/12/2026 · 0.10.15+92, ADR 078. Concessão experimental de nice -2/0 exclusivamente à própria thread de aplicativo autenticada, via QoS nativa reversível, revisão ADR 021 e controles negativos prévios. AET-062 3A/3B registra identidade AETP2, origem native-fresh-r1 e --verify para instalação parada sem conceder execução. O diagnóstico dirigido da Calculator depende de tela ociosa; referência build91 preservada.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 231028.GUkzdHdC (817 unitários, 25 ignorados), 231031.UbUlzZD3 e 231042.wsLmKU0G (Clippy), 231126.hmK0N3D8 (AET030), 231258.6yqBf1LR (CLI), 231328.Ol9YqTP4 (dashboard), 231331.qPAGHW2S e 231331.SDiWLc1S (versões), 231331.6WYctMes (CLI), 231333.hrTbhBoa (audit). Sem boot ou medição de desempenho.

## Build 91

20/12/2026 · 0.10.14+91, ADR 078. Correção do observer público de duração de animação na sessão imutável; diagnóstico causal de amostras inválidas; AET-062 instala APK autenticado ordinário inativo e registra recibo persistente, mantém execução dependente da admissão. Quatro controles dirigidos de navegação descritos no G12.4bk preservam cálculo e retorno, reprovados ainda pela exceção de prioridade.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 225024.YK9h0u6r (810 unitários, 25 ignorados), 225055.VkyvAwoR (manifesto APK real), 225056.tiq6yAgA e 225102.sveGqMqO (Clippy), 225130.kG9mdJjp (CLI), 225200.v47ye1wV (dashboard), 225203.jENrBpmM e 225204.IArmbSV9 (versões), 225204.JxU6hOSH (10 CLI), 225205.8qxTd111 (audit). Sem boot ou medição de desempenho.

## Série manual de Calculator em 20/12 · 22h40

O mantenedor enviou o terminal de cinco aberturas QuickCore com `--bench --repeat 5`, sem `-l`. Texto original de 23667 bytes, SHA-256 6c6cac6772951ba99168b3324cb5e58368b4ef4f64ed948a1216aea565cacb9e. Checagem do anexo em 224505.p5InfM5a confirmou cinco códigos 3 e nenhuma amostra válida. Houve apresentação de quadros, mas o detector de falha fatal em activity-probe.stderr recusou as cinco sessões. O resumo não fornece tempos nem memória comparáveis. n/d de memória compartilhada não significa zero.

A execução manual anterior 3af752f4 do build 90 conserva a exceção de prioridade da queued-work-looper. O terminal abreviado das cinco amostras não traz a primeira linha fatal de cada uma, então não atribuir individualmente a causa sem os logs completos. Manter ADR 084 e os controles de prioridade do ADR 021. O recorte G12.4bl melhora diagnóstico da amostra inválida sem aceitar os números. As medições de fluidez entre Activities ficam no plano AET-155.

## Build 90

20/12/2026 · 0.10.13+90, ADR 078. G12.4bi retirada modal com confirmação real e liberação de quadro pendente; G10.2e/f Clipboard e lista de acessibilidade; G9.8i coleta e recibo dos fios de vsync; G12.4bj/bk erros de supervisão e identificação independente da CLI/roteiro. Controle local de visita real no manifesto, não execução funcional. A validação de Settings e About será dirigida após a compilação.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 223419.mOJXIwDZ (CLI), 223452.PyIGjec3 (dashboard), 223455.aNejdjqA e 223455.Zo6gRD0d (versões), 223455.dI6IkdBQ (9 testes CLI), 223458.LRgJqOwO (counter-audit), 223147.wcR58aro (804 testes, 25 ignorados), 223223.2wNgJlNx, 223224.OgZX2AXA, 223238.BmMEHjFv e 223535.ghi85JiU (46 controles dos instrumentos). Sem boot ou medição de desempenho.

## Build 89

20/12/2026 · 0.10.12+89, ADR 078. AET-062 oferece `aether install --preflight APK` para autenticação e diagnóstico estático. O registro de admissão executável e a instalação atual continuam sujeitos aos critérios existentes. Inclui G7.5a, G11.10a, verificador das séries G e controle de visitas consecutivas. O novo relato de transferência com popup em uso (G12.4bi) ocorre também no código do build 88 e segue em correção; este build ainda não resolve a corrida.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 222107.VbLd4CEg (CLI), 222139.aTzuqpjw (dashboard), 222142.6fMQ0BnR e 222142.Y0eEQdPz (versões), 222142.S8AJCkhF (9 testes CLI), 222144.1KkhOaBE (counter-audit), e 221533.ukc8EPIx, 221615.3A2gRkx3, 221616.QRe1mnNJ, 221645.d36MBfuD e 221656.6BtQlAHE (lote anterior ao bump). Sem boot ou medição de desempenho.

## Build 88

20/12/2026 · 0.10.11+88, ADR 078. Correção de Settings e About para visitas explícitas do próprio processo, extras opacos com limite Binder, projeção de atributos do manifesto, além de G10.3aj e G11.13f. Foram incluídos os controles locais de G12.4bg–bh. A navegação visual aguarda coleta com a tela disponível e validação D.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 220545.aQWc5smw (CLI), 220635.Q4N3N7c8 (dashboard), 220640.uOm3lLyh e 220641.VUKEIebh (versões), 220641.sNZkFEcK (9 testes CLI), 220643.2TysmJXr (counter-audit); na revisão funcional anterior ao bump 220120.1KlyuxnD (790 unitários, 24 ignorados) e Clippy 220204.kw4w1Pj7 e 220213.hfZ2HPxJ. Sem boot ou medição de desempenho.

## Build 87

20/12/2026 · 0.10.10+87, ADR 078. Pacotes ausentes por inventário, configuração BLAST, ordem de quadros, opacidade, callback sem superfície e devolução no encerramento. Capturas instrumentadas be7a04ff e c2aa0b13 sem recusas de camada. Menu aberto e 7+8 preservado no retorno do conversor. Sessões ainda reprovadas pela prioridade. Primeira passagem 213037.xwAePoPW até 213234.FEmKCvTK com zero, 213258.Z9fBH8cT falhou sem keystore, corrigida a dependência do inventário em 60d23e04.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 213337.0i0sz5Ao e 213502.kxikAcWD (Clippy sem e com keystore), 213343.K2rmvi8M (áudio offline), 213418.X2s6FfSO (formatação), 213418.CXP9uOER (9 CLI), 213445.xikejr30 (AppSearch), 213446.ST5LkAdi e 213446.jB8H2s8i (builds), 213450.FdAItI18 e 213451.vfKmqUX8 (versões), 213451.tGVERt4U (PTY e dados ao vivo), 213459.MhaHSU7P (786 passaram, 22 ignorados), 213502.eEVZwIdx e 213502.NmXIgIr0 (4 Calculator e 1 Counter), 213512.fZRWX9NL e 213516.YXF6YYBS (dashboard e Clippy). Sem boot ou medição de desempenho.

## Build 86

20/12/2026 · 0.10.9+86, ADR 078. Entrega o último layout da janela pausada e a conclusão dos quadros em trânsito na troca de Activity. Menu e ida e volta com 7+8 preservado observados separadamente em coletas instrumentadas. Sessões reprovadas pela SecurityException em queued-work-looper. O PTY em 210741.AMrY8snZ pediu d7801eed0a já fora da retenção. Repetição com o lote 46d02f8460.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 210712.CiAoKWcm (rustfmt), 210713.2ACz2weT (CLI 9), 210735.kEp0xkoc (AppSearch), 210736.lr4lnAKO e 210738.acbYfX60 (builds), 210741.3j6JsQtr e 210741.5g1iqEoU (versões), 210822.TacffUwR (PTY), 210830.GSDGhix1 (779 passaram, 21 ignorados), 210859.KxvAGU06 e 210859.TyNKSmqJ (4 Fossify e 1 Counter), 210900.VMoB1xCT e 210909.IP96Mm2d (Clippy), 210914.IG9ZpUgM e 210917.kIdbqUpM (dashboard). Sem boot ou medição de desempenho.

## Build 85

20/12/2026 · 0.10.8+85, ADR 078. Uma visita privada no mesmo processo, com token próprio, preservação da origem, novo produtor gráfico no retorno e recibos entre superfícies. Implementação experimental. Não há aceite funcional.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 205331.jOwJGkMC rustfmt, 205331.JD64mLFw CLI 9, 205351.fvfHqKi7 AppSearch, 205351.TjRzDCts e 205353.8DN2jkf7 builds, 205356.Xtm4ym0v e 205356.ydpWekTH versões, 205357.mTsHZinY terminal, 205404.jw19LHOR biblioteca 778 e 20 ignorados, 205435.rCv91Kk0 três replays Fossify, 205435.jszZXJFY Counter, 205436.tN26EHmt e 205449.o4AY1pQW Clippy, 205454.RzpACpYS e 205457.yaDqbnCl testes e Clippy dashboard. Sem boot ou medição de desempenho.

## Build 84

20/12/2026 · 0.10.7+84, ADR 078. Ancoragem de PopupWindow pelo cliente da janela base, projeção privada do conversor e acompanhamento de consumidores de tethering. Troca após desenho ainda fechada.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 203859.sc4XxNDZ rustfmt, 203859.e2u1d80k CLI 9, 203921.tQ3wJGJd AppSearch, 203921.MEVnaRKY e 203923.6K7otC2B builds, 203926.VaQpKgH7 e 203927.0fFSufJZ versões, 203927.SiwwaBVA terminal, 203934.otzQ6zCJ biblioteca 775 e 20 ignorados, 204002.5rv1b1fW três reproduções Fossify, 204002.WDQfsxPP Counter, 204003.FhbKzDSI e 204011.LWVNhYcY Clippy, 204016.w4oKhX6u e 204019.nrtQRoAe testes e Clippy do dashboard. Sem boot ou medição de desempenho.

## Build 83

20/12/2026 · 0.10.6+83, ADR 078. O apresentador informa o fim da espera sem intervenção. Uma sessão manipulada deixa de ser uma amostra válida. Registro completo inclui PID de spawn e retirada no QuickCore e consultas às doze fachadas.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 202043.va4cDUcp (rustfmt), 202043.vn2F5LBr (9 CLI), 202123.gEkDXEt5 (AppSearch), 202123.B9EaGS2S e 202128.iGJX0AXo (build dashboard e CLI), 202133.1KOnQUPo, 25kbu1Zv e 202134.UCgGf3Rp (versões e PTY), 202141.ZqpSxNDi (773 biblioteca, 18 ignorados), 202236.B4q8DNIh e QEG1uf3M (dois desses selecionados, Calculator e Counter), 202237.rXNdrH4l e 202251.d8sCXkHw (Clippy keystore e padrão), 202300.U49bHGXP e 202305.4COSkb27 (dashboard e Clippy). Sem boot ou medição de desempenho.

## Build 82

20/12/2026 · 0.10.5+82, ADR 078. O benchmark exige os fluxos de diagnóstico dos participantes mesmo sem retenção. --repeat agrega nove fases em ns conferidas contra o total de inicialização e exibe as estatísticas em ms.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 200742.EFHEfNzL (rustfmt), 200742.cSpljK0s (9 CLI), 200823.Kl3MHAGw (AppSearch), 200823.LqD4TZ6c e 200827.sFuLdt17 (build dashboard e CLI), 200833.IjXPqfNd, sDMgtXQb e dmxwhvra (versões e PTY), 200840.e2Oa4Ciz (773 biblioteca, 18 ignorados), 200938.hlcPf8V3 e AWerZ0c4 (dois desses selecionados, Calculator e Counter), 200938.U4M72dIi e 200953.TXmp98Mp (Clippy keystore e padrão), 201001.hBu7ZRbF e 201006.T5FZz3Gq (16 dashboard e Clippy). Sem boot ou medição de desempenho.

## Build 81

20/12/2026 · 0.10.4+81, ADR 078. Validação da sessão visual nas confirmações do ciclo de vida (G9.8g) e escrita ao fim do volume com preservação do cursor em pwrite64 (G11.13e). Mantidos os perfis, a restrição de prioridade e o caminho CLI até Metal.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 195148.Je45HW3d (rustfmt), 195148.cW6iTaOd (CLI 8), 195231.I9mWpMlW (AppSearch local 1), 195231.HAEAxKau e 195236.3D75odSn (build dashboard e CLI), 195241.9bouTim4 e 195242.nfK5Imy4 (versões), 195242.Q5jt8Y3q (terminal), 195249.Six49TJK (biblioteca 772 e 18 ignorados), 195340.NbcMSirP e 195340.leg4Qz0Z (dois ignorados em separado, transição da calculadora e perfil Counter), 195341.kMod6FOE e 195355.HW0PGoOp (Clippy com e sem keystore), 195404.Swnua0ed e 195408.cQ1fgyM5 (dashboard 16 e Clippy). Sem boot ou medição de desempenho.

## Build 80

20/12/2026 · 0.10.3+80, ADR 078. Inclui a autorização de mapeamentos do índice do AppSearch em G11.13b/c, a resposta de display sob demanda em G10.3af e as contagens por sessão do --bench (G12.2ai). Sem mudança de regime ou concessão de prioridade.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 193555.zG8812s0 (rustfmt), 193555.xpI6TMHc (CLI 8), 193614.FV8K78MQ (AppSearch local 1), 193614.4lJxq74I e 193616.hA0rxrSP (build dashboard e CLI), 193619.yQo36A9v e 193619.i4xtuW4M (versões), 193620.3hybwL16 (terminal com atualizações), 193627.DWE3ld82 (biblioteca 769, 18 ignorados), 193657.8PAYHpA5 (um dos ignorados, perfil Counter), 193657.yrQJzWbl e 193708.kp8atZfP (Clippy com e sem keystore), 193714.WybvsHK6 e 193718.7ypSjvTC (dashboard 16 e Clippy). Sem boot ou medição de desempenho.

## Build 79

20/12/2026 · 0.10.2+79, ADR 078. Correção PATCH da inicialização gerenciada do 78, INetd 14 sem upstream e fstatfs do APEX AppSearch. [G11.12c e G11.13a](../169/hibrido-g11.md). Icing ainda encontra EBADF ao mapear o índice. Sem aceite funcional.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 190726.6viUnW0R (formatação), 190727.0woImZks (CLI 8), 190807.vIqh3CHT (AppSearch offline), 190807.jQeVdKMP e 190812.T9qVrjFH (build), 190819.hVD8N7VZ e Nmq16I1n (versões), 190820.xcS7RDae (PTY inclusive compacto e atualização ao vivo), 190827.BVsRB7FD (765 passaram, 18 ignorados), 190912.pgH1rXyb (perfil instalado), 190913.4ZwOCKwL e 190927.wV2qjwbZ (Clippy), 190935.WR8CeV8Y e 190939.VThLpoYG (dashboard 13 + 16 e Clippy). Sem boot ou medição de desempenho.

## Build 78

20/12/2026 · 0.10.1+78, ADR 078. Correções compatíveis após 9d4bf036. G12.5ad.3 admite um diálogo central com foco e recibo de apresentação no QuickCore. G11.11–13 no servidor gerenciado, incluindo o provisionamento local do AppSearch. Limites de transição depois do desenho e prioridade de thread preservados. Pendente observar em D.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 185638.i6XSOvf2 (rustfmt), 185639.sIoCI6TT (8 CLI), 185700.si09wgpZ (AppSearch offline), 185700.2ZjXEwHb e 185702.D35IsmIv (builds), 185705.QqNneDD6 e 185705.SUdoYSM1 (versões), 185706.MEZ76F7P (dashboard PTY), 185713.sk3g1k8t (764 unitários e 18 ignorados), 185740.UKuOyO30 (permissões instaladas), 185741.9z3NQSj2 e 185750.Dm7KPC6v (Clippy), 185755.pmzgu7Xd (dashboard 13 + 16), 185757.VBxMDrMM (Clippy dashboard). Sem boot ou medição de desempenho.

## Build 77

20/12/2026 · 0.10.0+77, ADR 078. Memória em run --bench nos três regimes, pico amostrado e repouso dez segundos após o Metal. Compartilhamento estimado à parte, sem somar RSS. Inclui G11.9–10 e G12.5ab–ad.2, admissão de diálogo ainda fechada. Na primeira bateria unitária 183113.rgN1IafG, 755 passaram e um controle de memória recebeu ESRCH durante a leitura de filhos transitórios. A prova mantém a descoberta dos descendentes e agora percorre as regiões apenas do pai e do filho que controla.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 183547.rKJvozfP (rustfmt), 183547.jwQY8B3R (8 CLI), 183608.lfOopFjI e 183608.3QPDW25m (builds), 183611.NqEUW4f9 e 183611.daBHwwQr (versões), 183611.8JUhVMhy (PTY), 183618.Odpi6I2i (756 unitários, 18 ignorados), 183648.8GnNUOVH (perfil instalado), 183649.7GHfxxpz e 183658.sMT0EOJ9 (Clippy), 183704.qQ6QjnIX e 183707.NMcO5gh9 (dashboard test e Clippy). Sem boot ou medição de desempenho.

## Build 76

20/12/2026 · 0.9.3+76, ADR 078. [Identidade e mapa do teclado](../169/operacoes-g10.md) no QuickCore. [Perfil gerenciado](../169/hibrido-g11.md) com JNI canônico 06b555c7 para SDR e propriedades sem HAL térmica, altitude v2 em VINTF. Boot real pendente em D.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 174839.3lrjbGNt (rustfmt), 174839.6Hqgt14e (7 CLI), 174901.jdUB1OZD e 174903.i6TSmSgY (dashboard e CLI), 174906.pdWUm1SY e 174906.FjXYIrvt (versões), 174907.A22UuDvk (PTY e atualizações), 174914.qphsAtdG (742 aprovados e 17 ignorados), 174947.jpCGCrSm (perfil de permissões offline entre os ignorados), 174948.1KPHOdQH e 175000.siARPLol (Clippy nos dois perfis), 175006.0zkBtijH (dashboard 13 + 16), 175009.VUioMOsA (Clippy dashboard). Sem boot ou medição de desempenho.

## Build 75

20/12/2026 · 0.9.2+75, correção compatível pelo ADR 078. [Fachadas](../169/operacoes-g10.md) de input 24, content 1 e 2 e input_method 36. Permanecem em aberto o dispositivo virtual, a segunda janela e a transição após o desenho.

Mac ARM64, release. Em ~/.local/share/aether-context-tools/logs/run-20261220- saíram com zero 173258.uEj4S5GV (rustfmt), 173258.w2zOFMjq (7 CLI), 173318.BIkbq2Xv e 173321.Ui6oepNk (dashboard e CLI), 173324.5mze1vtb e 173324.sONp6nsr (versões 0.9.2 build 75), 173324.RWW94KYq (PTY e atualizações), 173331.6boYo30D (739 aprovados e 17 ignorados), 173401.w3VEzzMI (perfil de permissões offline entre os ignorados), 173402.6xjMTruZ e 173412.61Bo2FxT (Clippy nos dois perfis), 173417.Qq3W1e16 (dashboard 13 + 16), 173420.nlD0cYVI (Clippy dashboard). Sem boot ou medida de desempenho.

## Build 74

20/12/2026 · 0.9.1+74 (ADR 078, correção compatível). [Consulta de estratégia do primeiro toque](../169/operacoes-g10.md) incluída no QuickCore. O controle da CLI não testa o gesto. Em D conferir Fossify e Counter nos três regimes.

Evidências locais em ~/.local/share/aether-context-tools/logs/run-20261220- com sufixos 171408.utUG9K3P (rustfmt), 171409.DEoMKT6E (7 CLI), 171429.qekQADqB e 171432.RnCY5xvE (release), 171435.tokRJK7G e 171435.mrzOmO0P (versões), 171435.AvvknEo8 (PTY compacto e atualizações), 171442.gVImK64G (735 aprovados, 17 ignorados), 171509.5WaKii5p (perfil de permissões e recursos offline selecionado entre os ignorados), 171510.Kh3cMPeq e 171520.mEsBweSj (Clippy com e sem keystore), 171527.UR9GEUSu (13 + 16 dashboard), 171530.6t7v3DSP (Clippy dashboard). Saídas zero.

## Build 73

20/12/2026 · 0.9.0+73 (ADR 078, nova capacidade pública). APK temporário no QuickCore experimental pelo caminho normal de instalação e lançamento. [G6.7z](../169/pacotes-g6.md). A execução com APK pertence a D.

Evidências locais em ~/.local/share/aether-context-tools/logs/run-20261220- com sufixos 165537.PiRS25cn (rustfmt do recorte), 165537.rMv2VE3g (7 CLI), 165603.2gkhpdr4 e 165607.VVMIwioA (release), 165610.UDXZCwM0 e 165611.6VVq58fD (versões coincidentes), 165611.5ivcGCYC (PTY, atualização ao vivo), 165618.qXrbLM4l (729 aprovados, 17 ignorados), 165646.Op3CZyL2 e 165646.IshGHtJO (dois controles offline de pacotes e permissões selecionados entre os ignorados), 165646.Ja53THNs e 165656.XKA31PlF (Clippy com e sem keystore), 165701.koFNmEde (13 + 16 dashboard), 165704.kFT5vr8m (Clippy dashboard). Todos com saída 0.

## Build 72

20/12/2026 · macOS ARM64 · 0.8.4+72 (ADR 078). [Causa do encerramento no clique e correção](../169/janelas-g12.md). Sem alteração de privilégios. Cliques e apresentação ainda sem aceite.

evidence-run, todos zero. Rustfmt 134448.BOlCIdH6, CLI sete testes 134448.ctAW9F5M, builds dashboard e CLI 134506.VupakVTZ e 134508.1xgaKTP6, versões 134511.3xOHtKyx e 134511.akNSXj2l, PTY 134512.dO1PUtAQ, biblioteca 713 passaram e 12 ignorados 134519.1SbNEhny. Troca de Activity e consulta do APK locais 134547.DPQNd6xF e 134547.kF3LVMRh, QoS 134547.BsPNhvBE. Clippy com e sem keystore 134547.A5dgr8v9 e 134557.SihRYtRp. Dashboard 29 testes e Clippy 134602.oYWRpNpA e 134605.oPOr74Th.

## Build 71

20/12/2026 · macOS ARM64 · 0.8.3+71 (ADR 078). [Extensão e relayout](../169/janelas-g12.md). Sem alteração de privilégios. Cliques e apresentação ainda sem aceite.

evidence-run, todos zero. Rustfmt 133429.fpiHy5XW, CLI sete testes 133429.DpG5LdNW, builds dashboard e CLI 133447.qCmwQIhj e 133450.cSzQlZ3u, versões 133453.NqiA4gjW e 133453.hq7D5kHU, PTY 133453.6FUZDCLw, biblioteca 711 passaram e 12 ignorados 133501.G95KCqGY. Troca de Activity e consulta do APK locais 133529.DGKU9eHX e 133529.k1RBXsOD, QoS 133529.Jidxucur. Clippy com e sem keystore 133529.FkHCRHVR e 133540.EkcuKuu6. Dashboard 29 testes e Clippy 133546.prEUhIZ3 e 133548.iWU4G3Pl.

## Build 70

20/12/2026 · macOS ARM64 · 0.8.2+70 (ADR 078). Correções internas da transição de Activity no QuickCore experimental. [Pedidos originais e limites da comparação local](../169/vinculo-g12.md). Sem alteração da interface pública, de permissões ou do escalonamento. Confirmação funcional pendente em D.

evidence-run, todos zero. Rustfmt do recorte 131651.K55clAUL, CLI sete testes 131651.4ZcsUuKX, builds dashboard e CLI 131711.m5kQ0Has e 131714.Q5nZ3kgE, versões 131717.IVGIAsU0 e 131717.frgQ3Ig3, PTY 131717.rPndt6u2, biblioteca 708 passaram e 12 ignorados 131725.Fj6L0cP2. Repetições isoladas da troca de Activity e consulta do APK 131752.bGco1LFE e 131752.OdAtTOMh, QoS 131752.JBeP7xXI. Clippy com e sem keystore 131752.48jhPUzX e 131801.OI4X69Yv. Dashboard 29 testes e Clippy 131806.fxuXiJ9Z e 131809.KtYZSlOb.

## Canal de eventos no build 69

20/12/2026 · 0.8.1+69, macOS ARM64. A especialização da AET-170 agora imprime `art: visual target=` no worker de referência. Os consumidores continuam exigindo os quatro eventos e a confirmação de cada redimensionamento. O DEX visual 01af4a4d e a CLI devem ser atualizados juntos. [Coleta original](../169/vinculo-g12.md) reprovada. Em D repetir com e sem --bench, conferir falhas fatais mesmo com --no-evidence e investigar a resposta incompleta separadamente.

evidence-run · javac 25 e d8 36.1.0 130518.3ZWMhKGv, build-direct visual com hashes fixos 130528.IYkSKNrp, rustfmt recorte 130531.286au848, CLI 7 testes 130531.mH0kxubN, builds dashboard e CLI 130552.PraZLF9O e 130554.RJizSolu, versões 130557.vE6TKGZl e 130557.yzg86mgi, PTY 130557.qc7J3zo9. Python visual_layout, visual_ownership, hosted_launch, counter_clicks (36) 130604.sYMpcsKg, 130604.6UK9pRDf, 130604.0ZElraW2, 130605.ucj1MTzt. Biblioteca 705 passaram, 11 ignorados 130605.lrFU1qeF. Clippy com e sem keystore 130629.kiqPL2co e 130637.U0UgSums. Dashboard 29 testes e Clippy 130641.CGTFR6ti e 130644.PU1LDRVG. Saídas zero, sem boot.

## Retenção da CLI no build 68

20/12/2026, macOS ARM64, versão 0.8.0+68 (ADR 078). Evidências locais por evidence-run, na ordem rustfmt do recorte, sete testes da CLI, builds dashboard e CLI, versões de ambos (CLI primeiro), PTY do dashboard, biblioteca release keystore (697 aprovados, onze ignorados), Clippy release com e sem keystore, testes do dashboard (29) e Clippy do dashboard. Saídas zero. Identificadores 124213.u49MDtxH, 124213.OWW6pCGQ, 124246.jUJd83kJ, 124250.RJtnEIoh, 124255.9zmasdwS, 124255.aXxjL39L, 124256.okzJ70TF, 124303.FohjeiCM, 124345.4PjdSl6R, 124358.lUWjMNGZ, 124405.Kf96AdW8 e 124409.srAiiCy8. Sem execução Android.

`aether run counter --regime quickcore --bench --repeat 5 -l --no-evidence`. O alias plural também é válido. O coordenador remove apenas --repeat e o respectivo número. Cada filho recebe a mesma política. Sem -l o comportamento de descarte já era o padrão. Com -l o plano do QuickCore vai ao terminal e os fluxos stderr da sessão são lidos após a supervisão, sem ativar rastreamento de laboratório ou publicar a pasta. -e e --only continuam dependentes de -l. Sem a opção, -l mantém os artefatos como antes.

O descarte usa Scratch nos dois caminhos de execução e também no provisionamento temporário admitido. Ainda há escrita temporária para a sessão e verificações antes da limpeza. O volume instalado permanece intacto quanto à retenção e mantém as alterações normais do aplicativo. Não há varredura de outras pastas, nem garantia de limpeza após SIGKILL. Nenhuma mudança nos controles de identidade, logs fatais, revogação ou relógios. A saída no terminal pode aumentar o tempo de retirada. Em D cruzar as três composições, sucesso e falha, repetição, diagnóstico filtrado, ausência de pasta nova após retorno e preservação de sessões anteriores.

## Medição do build 67

20/12/2026 · macOS 27 ARM64 · Android 15 r1 · etapa C · ADR 078. A opção pública de medição incrementa MINOR para 0.7.0 e a entrega executável incrementa o build global para 67. M07 continua bloqueado.

`aether run counter --regime quickcore --bench --repeat 5`. Aceita também systemserver e hybrid, aliases, pacotes e caminhos já admitidos pelo respectivo regime. QuickCore ainda exige instalação prévia. Sem --repeat, uma abertura. Com --repeat, N processos da CLI desde main, inclusive a primeira amostra, sem aquecimento, descarte de extremos ou limpeza de caches. O coordenador fica fora da medida. Contar falhas, devolver erro se faltar qualquer amostra e reportar separadamente estatísticas de abertura e retirada dos casos válidos. Mediana central e p95 de ordem ceil(0,95 N). --hold e --bench se excluem. -l conserva evidência individual. Sem -l a CLI mantém a política de descarte do run normal.

- Relógio de uptime Darwin sem suspensão. Entrada de main antes dos argumentos até presentedTime do primeiro drawable do produtor, confirmado por conclusão Metal e apresentação. O produtor é o PID do worker conferido no canal existente. Não incluir painel, janela exposta, mero envio à GPU nem drawable descartado. O recibo identifica conteúdo do app, sem garantir legibilidade, fim de splash, interação ou dados carregados.
- Partição em ms. Entrada até lançamento do adaptador ou início do domínio direto (inclui eventual provisionamento). Serviços e admissão até spawn. Duração de spawn. Processo recém-criado até attachApplication, incluindo ART e eventuais esperas de liberação. Attach até bindApplication. Vínculo até finishAttachApplication. Despacho até scheduleTransaction. Activity até recebimento do quadro no apresentador. Recebimento até Metal. Os marcos Binder medem despacho aceito, não a duração de callbacks isolados. Rastrear somente os quatro pares de interface e operação do PID autorizado. O r1 chama finishAttachApplication em ActivityThread.java 7544.
- O fechamento usa o mesmo pedido da janela após recibo, drenagem e revogação. O intervalo posterior à apresentação termina no retorno do run, inclusive supervisão e limpeza. Pressão do host no início e modo de energia de pmset após a retirada. Não contar saída com falha fatal, PID divergente, tempos ausentes ou fora de ordem, recibo inválido ou sem revogação. Séries com falhas ficam incompletas.
- Em D comparar nos três regimes abertura manual e automática com Counter e APK independente. Confrontar preview.stdout e startup.txt ou authority.stdout, PID, tempos, revogação, ausência de processos e repetição. Incluir APK temporário apenas onde admitido. Controlar descarte do primeiro drawable, tela bloqueada, erro de vínculo e queda do worker. Comparar custo com coleta desligada e energia constante. Não há latências validadas nesta entrega.

## Verificações locais

evidence-run, prefixo run-20261220-, saída zero. Rustfmt do recorte 114024.pKk6skYL, sete unitários de CLI 114025.zU9BUJYh, py_compile 114043.UFSMFZKF, builds release dashboard e CLI 114043.WN8x8QxP e 114046.EeEpFGiL, versões 114048.rERyBFft e 114049.IxJn19c3, terminal PTY 114049.w9YQtaCK. Biblioteca com keystore 114057.SjqoXnC1 (693 passaram, nove ignorados), Clippy -D warnings com e sem keystore 114120.LDBLBD7d e 114128.2sR4V9Hp, 29 testes do dashboard e Clippy 114132.sMOQZkAk e 114135.yxxlGWhZ. Sem abertura Android pelo agente.

## G12.2ah · Memória do processo e da sessão

20/12 · AET-043 e AET-169. A mesma janela inicia a espera de dez segundos após o primeiro recibo. A composição confere o fechamento do produtor no canal existente antes de autorizar finish. No caminho gerenciado usa a geração e o PID do pedido F. No direto usa o pedido Close verificado pelo compositor. Repouso inclui o trânsito do pedido, depois há uma inspeção separada e só então a retirada supervisionada. Uma perda, encerramento prematuro ou ausência do app invalida a amostra. Manter o aparelho sem interação. Os marcos iniciais, logs transitórios, verificações obrigatórias e o código de saída mantêm seus contratos.

A árvore parte da CLI daquela execução, exclui o agregador externo e inclui o próprio observador. Período alvo 100 ms desde antes da abertura até a retirada. Soma de ri_phys_footprint dentro da mesma varredura. Relatar o maior total observado e também máximos individuais por PID e instante de criação. Processos ou picos mais breves que a amostragem podem escapar. O custo de instrumentação faz parte da amostra. O RSS por processo não é somado.

Darwin SDK local e [proc_info.h do XNU](https://github.com/apple-oss-distributions/xnu/blob/main/bsd/sys/proc_info.h). No repouso, estimativa dos objetos compartilhados residentes. Para cada objeto, offset e extensão coincidentes, elimina aliases por processo e toma a segunda maior quantidade de páginas compartilhadas entre processos distintos. Conta no máximo uma vez cada ID, sem adicionar ao footprint. O kernel não identifica página por página nessa interface. Visões parciais e páginas diferentes no mesmo intervalo limitam a estimativa. Falta de acesso, perda do processo ou orçamento de dois segundos excedido produz n/d, nunca zero artificial. Em repeat a estatística de cada métrica explicita seu denominador.

Mac ARM64, run-20261220-182334.Q8BjJmQn e 182334.CQ7li6xq, sonda local com um mapeamento anônimo compartilhado por pai e filho. Mesmo ID e uma página residente compartilhada em cada vista. 182659.6Td1c9Sn, árvore real com filho e recusa de geração adulterada. Controles finais 182921.dymyepkI, 182921.39BwPn4Y (756 passaram e 18 ignorados), 182948.xNgz8IBu, 182954.ZTUkcaip (8 CLI), 183009.Mga69HGp e 183005.TQJc3XAI. Formatação, Clippy nos dois perfis e sintaxe do adaptador limpos. Em D, cruzar cada árvore com os PIDs observados de Counter e APK independente nos três regimes. Verificar ausência de órfãos, 10 s, contagem e pressão, repetição e sem evidência. Nenhum número de desempenho do app nesta etapa.

## G12.2ai · Concorrência por sessão

20/12 · Mesma árvore de G12.2ah nos três regimes, incluindo o observador da CLI. O maior número de processos simultâneos e o maior número de threads simultâneas têm séries próprias em --repeat. Threads por PID e criação no pico físico e em repouso, traço para processo ausente. Linha bench maxima antes das duas linhas finais preservadas. Mantida a identidade de libproc, sem solicitar ofertas opcionais de Binder nem ler argumentos. Corrigida a numeração da extensão de memória, pois G12.2af identifica o provedor privado.

Mac ARM64 release keystore em ~/.local/share/aether-context-tools/logs/run-20261220-193452.AsBqos7U (startup 4/4, pico com dois processos e quatro threads, máximos 3 e 8 em instantes distintos), 193517.JWR2K0Nx (CLI 8/8, extremos inferiores ao observado recusados, estimativa ausente distinta de zero). Matriz real dos três regimes em D.

## G12.2aj · Séries intercaladas do laboratório

20/12 · Somente em G, com instalação e estado de cache documentados, executar por evidence-run python3 -B tasks/evidencias/169/bench_regimes.py counter --rounds 5 (substituir o alvo e a quantidade pelo estrato planejado). O executor abre um processo por caso, S H Q em ordem, com --bench -l nos três, sem aquecimento. A cada abertura verificar ociosidade mínima de 60 s. O manifesto precisa identificar o regime e o dono padrão corretos. O executor guarda os logs antes da rotação e verifica ADR 084. Falhas não interrompem os próximos casos independentes e impedem publicar o comparativo. O mesmo vale para regime, energia, pressão ou build divergentes. A repetição da CLI continua disponível por regime sem o coletor.

Em comparison/report.json, mínimo, média, mediana, p95 e p99 por posto superior, máximo e desvio padrão populacional. Tempos em ns, memória em bytes, contagens inteiras por amostra. Se faltar uma leitura de compartilhamento, toda essa coluna fica nula no respectivo regime. Fases e PIDs ficam por sessão. Não comparar o primeiro quadro de b55 desde session.prepare diretamente com o intervalo CLI → Metal. A pressão inicial e energia final não garantem constância durante a sessão.

Mac ARM64, python3 -B -m unittest discover -s tasks/evidencias/169 -p bench_regimes_test.py. ~/.local/share/aether-context-tools/logs/run-20261220-195401.n0386jhe 4/4, após conferir o proprietário e a ociosidade 195441.ohUos1wn 5/5. Saídas e sessões sintéticas, nenhuma medida real ou aceite.

## G12.2ak · Diagnóstico antes do descarte

20/12 · Mac ARM64. Nos três regimes o bench exige stderr do app e da janela e apresentação e revogação no stdout da janela. S/H exigem também managed.stderr. Erros de coleta chegam ao filtro antes da remoção com --no-evidence. A instalação sem janela permanece independente. Em ~/.local/share/aether-context-tools/logs/run-20261220-, 200329.pGn4L757 passou 9 testes de diagnóstico, inclusive ausências, descarte e exceção intencional reproduzida em stderr, 200423.BRevGKaG passou 4 de startup e 200423.hiKWdHTz e 200433.YY8qxMUQ passaram Clippy release com keystore e padrão. Sem execução de APK.

## G12.2al · Distribuição por fase

20/12 · CLI e laboratório G conferem os nove intervalos em ns antes de agregar. A soma deve coincidir com a apresentação menos a entrada. O período até attach inclui o ART e o restante da preparação no processo. Shutdown continua separado. Mac ARM64, logs locais run-20261220-200637.09G4bJgr (6 testes Python), 200638.RvBjiE7z (9 CLI), 200717.8G30LQax e 200718.lWv1qFa2 (Clippy release keystore e padrão). Controles de cardinalidade, sinal, soma e overflow. Sem medições novas.

## G12.2am · Repouso observado e fechamento automático

20/12 · Interação entregue, redimensionamento ao vivo e transição de tela cheia invalidam a amostra. O evento continua entregue. A janela só transmite uma indicação de interrupção no log do temporizador, sem dados da entrada. O leitor exige apresentação, temporizador concluído, pedido de fechamento e revogação em ordem. Quadros animados e ajuste inicial do AppKit não contam como interação. Conservar a verificação de dez segundos no relógio monotônico e o fechamento normal. Mac ARM64, release run-20261220-201854.LkddxLLT (Swift de produção e 3 testes de startup), 202015.8UI43l2o e 202030.UTTPmMIS (Clippy keystore e padrão). Sem interação real. Em D incluir clique, fechamento manual e resize negativo em cada regime, além do caminho sem intervenção.

### G11.18 · Custo do ajuste de descritores na Calculator

21/12, QuickCore, org.fossify.math, CLI release --bench -l, sem aquecimento. Lote 20261221-134653-ba26696fe3, 104652.7E4VbtDU. Dez aberturas intercaladas no build 97. Uma por condição foi reprovada por interação durante o repouso, confirmada pelo mantenedor. Permanecem no lote, fora das estatísticas. As oito válidas têm pressão inicial Normal e lowpowermode=0. Tempos em ms da entrada da CLI à apresentação pelo Metal. P95 por posto superior.

| Soft de entrada | n | Mínimo | Média | Mediana | p95 | Máximo | Encerramento mediano |
|---|---:|---:|---:|---:|---:|---:|---:|
| 256 | 4 | 2783,50 | 2967,61 | 2968,49 | 3149,95 | 3149,95 | 139,88 |
| 1048575 | 4 | 2680,63 | 3014,42 | 2855,86 | 3665,32 | 3665,32 | 61,52 |

A mediana e a média variaram em sentidos opostos. Essa coleta pequena compara condições de entrada do mesmo build e não isola uma regressão entre versões.

Referência de versão. Compilar o código de dc4a5011 em outro diretório (104918.Q7rsAE79) introduziu um caminho indireto recusado com ENOTDIR. Lote 5e523dd652 inválido para comparação. A primeira recompilação com o caminho original do checkout em CARGO_MANIFEST_DIR (105053.1CILssrH) teve SIGABRT do rust-objcopy por libLLVM ausente e foi descartada. Recompilação limpa 105143.r3BjNXJ2 com o diretório lib da toolchain disponível para o compilador, sem mudar runtime, isolamento ou autorização. Os lotes ef5a8e5767 e 7a235eda3c ficaram bloqueados por interação recente antes de iniciar os apps.

### Comparação intercalada da Calculator no QuickCore

Lote 20261221-135328-f575fb965f, 105306.BRdeqiFC. Mac ARM64 de 8 GB, mesmo perfil, mesmo limite herdado alto (1048575), sem pré-aquecimento, --bench -l. O build 96 recompilado e o 97 de da8f484e usaram a mesma árvore de dados. Ordem 96,97,97,96,96,97,97,96,96,97. Dez aberturas válidas com apresentação e revogação, todas com pressão inicial Warning e lowpowermode=0. Tempos em ms, p95 por posto superior.

| Build | n | Mínimo | Média | Mediana | p95 | Máximo | Encerramento mediano |
|---|---:|---:|---:|---:|---:|---:|---:|
| 96 | 5 | 2276,39 | 2402,39 | 2346,57 | 2701,37 | 2701,37 | 47,93 |
| 97 | 5 | 2353,99 | 3017,35 | 2519,73 | 5290,17 | 5290,17 | 50,82 |

Mediana +173,16 ms (+7,4%). Manter a última execução. Ela gastou 700,54 ms em preparação e 2014,47 ms em serviços antes do spawn, ante 353–394 ms em serviços nas demais do build 97. O host registrou 30208 swapouts nessa janela de medição (inclui repouso), zero nas demais. A leitura inicial do compressor foi 3030 MiB. Não há resolução temporal para atribuir a demora ao swap. A variação começa antes do ajuste do worker e o limite já era maior em ambas as versões. Repetir sob pressão Normal na etapa de desempenho, sem descartar valores extremos. Não há equivalência demonstrada.

### Calculator · builds 100 e 101 no QuickCore · 21/12/2026

Mac ARM64, 8 GiB, alimentação externa, limite herdado 1048575. CLI release, versão 10 do pacote org.fossify.math no volume legado. Sem aquecimento artificial. Sufixos de run-20261221- do evidence-run. A primeira série do 101 com `run org.fossify.math --regime quickcore --bench --repeat 5` (123041.uBwTEU7q) teve 5/5 válidas, mínimo 2107,61 ms, média 2681,64, mediana 2543,48, p95 e máximo 3648,41. A publicação do launcher pelo usuário ocorreu no mesmo minuto. Conservar essa série separada.

Comparação posterior pelo mesmo comando sem --repeat, alternando processos de release do 100 (4e972b66) e 101 (accbc9bb), com os mesmos dados. Referência recompilada em cópia temporária de git archive, CARGO_MANIFEST_DIR da árvore original para os insumos do runtime. Descartada 123217.paCBnGPF com SIGABRT de rust-objcopy por libLLVM ausente. Compilação limpa 123324.eSXD7oHF com lib da toolchain no ambiente do compilador. Ordem 100,101,101,100,100,101,101,100,100,101. Evidências 123427.lJyOzhKY, 123441.xzFPXVdd, 123454.gjsgJSZ6, 123506.fFYpl8CY, 123519.nu3cQaN5, 123532.VxQN0rmH, 123545.z57cwInI, 123558.GobaE24y, 123610.rMae4B9w e 123623.UFqRRnyw. Dez saídas válidas, sem marcadores fatais nos fluxos, pressão inicial Normal e lowpowermode=0.

| Build | Mínimo ms | Média ms | Mediana ms | p95 e máximo ms | Encerramento mediano ms | Pico mediano MiB | Repouso mediano MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| 100 | 2068,03 | 2268,62 | 2159,67 | 2732,42 | 80,37 | 290,72 | 256,18 |
| 101 | 2100,19 | 2197,24 | 2134,58 | 2349,31 | 81,89 | 283,65 | 248,68 |

A diferença observada de 25,09 ms na mediana (1,16%) é pequena diante da dispersão. Cinco observações por versão fazem o p95 coincidir com o máximo. A mediana da preparação passou de 250,19 para 247,26 ms. A abertura de um volume já preparado não mede o benefício de antecipar trabalho da primeira execução para o instalador. Medir esse caso separadamente em volumes novos. O tempo de repouso e o encerramento ficam fora da medida CLI até Metal.
