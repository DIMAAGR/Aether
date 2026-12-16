# Pós-M06 · custos da sessão gráfica e controles de posse

**Em andamento em 16/12/2026.** Mac Apple Silicon M3, 8 GB, macOS 27.0, Python 3.11. Controle funcional da revisão 8366388, [43 casos](../118/lote-m06.md). A frente experimental mantém a instalação assinada, o controle do PackageManager, os volumes privados e a política de credenciais. Ainda não há série de abertura fria ou quente aprovada.

## Operações isoladas

[20 pares intercalados](host-gates.jsonl) por operação. Rodar `python3 tests/differential/hosted_gate_lab.py` no checkout provisionado. Mediana, desvio absoluto mediano e p95 do tempo de parede em ms. CPU soma usuário e kernel do chamador e de filhos já recolhidos. O escritor de sinais é comum aos braços e fica fora dessa contagem. O JSONL guarda carga do host e amostras individuais.

| Operação | Mediana | MAD | p95 | CPU mediana | Falhas |
|---|---:|---:|---:|---:|---:|
| Três leituras de inode com xattr | 11,201 | 1,532 | 23,416 | 10,277 | 0/20 |
| Três leituras Darwin sem subprocessos | 0,135 | 0,022 | 0,344 | 0,138 | 0/20 |
| Sinal após 2 ms com polling de 25 ms | 32,872 | 2,281 | 35,284 | 0,244 | 0/20 |
| Mesmo sinal com kqueue | 3,195 | 0,039 | 3,386 | 0,219 | 0/20 |

Os três acessos precedem a entrega do APK. Consultar os bytes exatos sem seguir o último link, em cada aquisição. O supervisor já possuía uma implementação Darwin no ensaio de sandbox. A mesma primitiva atende agora a ambos. A fila da espera nasce somente após EOF sem o marcador e observa escrita e saída. Reabrir o teste com `aether test local --only host_readiness_test`. O erro de protocolo de contexto em Python 3.11 no primeiro ensaio exigiu fechamento explícito da fila. Preservar um marcador inteiro antes de avançar. A linha de exceção da thread principal também interrompe a espera pela conexão do WMS.

## Controle gráfico

[Extrato da baseline](f5779874ca.jsonl) gerado com `python3 tests/differential/graphics_profile.py target/differential/suites/m06/20261216-153853-f5779874ca` ou com a cópia preservada das mesmas trilhas. A análise exige uma geração por caso, confirmação de dono e retirada. Não reutilizar o resultado de uma geração para validar outra.

- `host_ms` começa em session.prepare, **depois** da entrada da CLI. O primeiro recibo de apresentação Metal precisa pertencer ao intervalo do apresentador. O instante de observação do conteúdo no ensaio visual tem outra origem. Instalação, cache de página, tempo anterior da CLI e reabertura com ambiente ativo precisam de controles distintos.
- `main_thread_ms` guarda nome, duração inclusiva, tempo residual sem filhos diretos e profundidade. Empilhar aberturas e fechamentos pelo PID e TID principal mesmo entre tags. Não ordenar por hora civil nem somar threads paralelas. O residual inclui espera e trabalho sem instrumentação. Marcadores sem par ficam em `unmatched` e o residual afetado fica nulo. A versão preliminar usava intervalos arredondados e contou filhos em duplicidade no Counter e no Keyboard.
- `resources` são amostras dos workers observados. O maior footprint individual não mede a memória total do grupo. Um worker iniciado não equivale a um processo residente. A CLI pública instrumentada inicia e recolhe 17 workers no controle. A bateria visual com verificações adicionais inicia e recolhe 44 em cada cenário individual.

| Cenário | Preparação até primeiro recibo Metal (ms) | Criação do PackageManager inclusiva (ms) | Residual (ms) |
|---|---:|---:|---:|
| CLI com Counter instalado e -l | 13.279,938 | 1.541 | 1.306 |
| Hello | 13.282,428 | 1.169 | 929 |
| Counter | 11.384,317 | 1.069 | 856 |
| Input | 14.335,277 | 1.127 | 906 |
| Teclado no Input | 10.677,997 | 1.099 | 884 |
| Layout | 11.552,111 | 1.161 | 917 |

Na CLI, StartServices durou 4.881 ms incluindo 1.770 ms de StartPackageManagerService. A varredura de sistema usou 684 ms com 11/18 entradas em cache. A thread de parsing relatou 367 ms para Shell e 139 ms para framework-res. Esses custos se sobrepõem à sequência principal. Não há prova de que o residual inteiro seja removível.

## Elegibilidade do cache de pacotes

O [PackageCacher do AOSP r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/parsing/PackageCacher.java) compara [st_mtime](https://developer.android.com/reference/android/system/StructStat) em segundos e confere o caminho desserializado. A projeção criava diretórios novos. Isso invalidava até pacotes imutáveis. Após obter o bloqueio exclusivo do volume, conferir a versão do perfil, o digest do APK projetado e a entrada privada do parser. O mtime do diretório projetado passa a representar a última modificação da árvore de origem, incluindo o próprio APK. Manter intactos o pacote, o cache e o arquivo de origem. O Android ainda decide o aproveitamento.

O [lock](../../../src/core/app/activity/package_cache.lock) registra caminho, hash do pacote de plataforma já admitido, nome da entrada e hash do resultado do parser. A extração conferiu igualdade em quatro volumes independentes (Hello, Counter, Input e Layout). Não admitir APKs por esse mecanismo. Regerar somente após nova varredura original em volumes independentes e revisão do produto e parser. Escopo de quatro pacotes sem splits. Não estender a dados de terceiros. Sem prova compatível, conservar a projeção nova. Recusar troca de conteúdo da projeção e caminhos indiretos de cache. A primeira reprodução em cópias reconheceu dois de quatro diretórios. A gravação dos outros dois atravessou a fronteira do segundo. Considerar a data mais recente do diretório e arquivo reconheceu quatro em cada volume. Os sete controles locais cobrem expiração, alteração, links, permissões, ausência e perfil diferente.

## Tentativas e limites

- Lote 8e3e63b51f e repetição com a detecção antecipada de falha principal em 134045.IQuGOagR. Seis casos locais ao final. CLI fdcfac0884 passou 2/2. Rust 46/46 testes de display, incluindo recorte quadrado, restauração e retirada do produtor. Sem alegação de substituição completa do WMS.
- Lote gráfico e2a5e9170d anterior à otimização de cache. 38/43 aprovados. Layout, Counter com Layout e perda de processo com Layout registraram interrupção do arrasto por falta de foco nos passos 1, 6 e 9. Duas verificações de Layout ficaram bloqueadas. Preservar FAILED até repetir. A classificação LayoutFocusInterrupted exige também CANCEL e a sequência inicial esperada.
- Lote M05 4f5066ae35. O caso reset-restored parou antes do exercício do IVold. O [Bionic](https://android.googlesource.com/platform/bionic/+/android-15.0.0_r1/libc/bionic/system_property_set.cpp) informa -1 interno para uma leitura curta. A reprodução de transporte registrou EOF após 135 operações no controle 134522.ZGcYt6Ku. Trocar recvmsg, antecipar poll ou encerrar apenas a escrita não resolveu. Manter o direito enviado por SCM_RIGHTS até a resposta passar pelo serviço preservou 10 × 4.096 resultados alternados no ensaio 134623.UBh4UchA. Três testes em 134711.fx9NzWQJ incluíram EOF parcial, negação e independência da próxima resposta. Um participante que abandone o canal sem shutdown pode ocupar sua espera até o prazo original de 2 s. Nenhuma repetição automática de escrita.
- Coleta via evidence-run com restauração da umask original no subprocesso. Preservar o controle 8366388 e reverter cada mudança isoladamente em uma sessão nova. Não somar ganhos isolados nem concluir a campanha a partir da soma dos testes.
