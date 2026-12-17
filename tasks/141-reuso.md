# AET-141 — Eliminar consultas e cargas repetidas

**Em andamento** · Pós-M06 · QuickCore, PackageManager e ART · depende de AET-133.

## Implementação

Separar scanner, escrita de settings, projeção de JARs, hashes e DSO por instalação, build, sessão e app. Vincular reuso ao artefato imutável, versão, assinatura e geração. Invalidar atomicamente em update e remoção. Preservar W^X.

## Matriz e aceite

Comparar bytes lidos, chamadas, faltas e custo exclusivo com cache frio e quente. Exigir redução verificável das leituras repetidas e recusa integral de mutação concorrente, manifesto trocado e cache de outro ambiente.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Projeções APEX em 16/12/2026

O caminho anterior lia os quatro contêineres e todas as árvores em stage_role_apex e repetia a validação em check_classpaths. O supervisor agora confere o conteúdo da árvore privada que o consumidor vai usar e passa a mesma árvore para a análise dos classpaths. A leitura avulsa mantém a verificação integral. Preservar pins, revogação imediatamente antes da publicação, entradas exatas, verificação do contêiner na abertura pelo worker Rust, metadados e controle de Tethering. Rejeitar links, duplicações e erro de leitura. Não reter confiança entre sessões.

[Ensaio ABBA × 5](evidencias/141/apex.jsonl), Python 3.11 em macOS ARM64, quatro módulos da sessão pública bd062a92ed e classpaths de assets-clock. Comparar stage_role_apex seguido de check_classpaths na revisão 5743342 com a preparação integrada atual. Criar snapshot privado novo com manifesto vazio em cada tentativa. Comparar os bytes da lista de papéis, manifesto e inventário. Dez tentativas por variante, todas idênticas na saída. A mediana de 196,804 ms (190,505–316,087) caiu para 150,263 ms (145,253–209,072). Uma passagem evitada sobre 172.818.088 bytes lógicos, sem inferir I/O físico nem ganho ponta a ponta.

[Serviços e callbacks](evidencias/125/inventory-bd062a92ed.jsonl) e [perfil público anterior à mudança de APEX](evidencias/125/counter-bd062a92ed.jsonl). M06 [42/43](evidencias/141/m06-bd062a92ed.jsonl), com CANCEL durante drag. Após a alteração, [rota pública e perda de Layout em par](evidencias/141/retest-8593809701.jsonl) passaram em nova execução. M05 [38/42](evidencias/141/m05-aeb2606cdb.jsonl) inclui M00 aprovado, erro de fixture por hashtree_root ausente, recuperação recusada e dois dependentes bloqueados. Corrigida a fixture, 14 controles isolados aprovados. AET-139 mantém o diagnóstico de recuperação.
