# QuickGate Kernel e a arquitetura do Aether

[ADR 072](../decisions/decisoes.md#adr-072--m06-com-autoridade-composta) · M06 reutiliza a cena privada e o foco Rust. Manter a política upstream não dispensa autorização por geração na aquisição, na apresentação e na entrega de eventos. A janela AppKit pertence à concessão. Revogar e drenar antes do descarte. AET-119 consolida a migração após M06.

**Decisão aprovada** quanto à direção, registrada no [ADR 008](../decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição). O QGK orienta o comportamento do Aether, não apenas a organização dos diretórios: posse explícita, estados representados por tipos, RAII, composição explícita e resolução seguida de invocação direta. Os mapeamentos específicos e as etapas da seção 16 continuam como propostas e não criam obrigações de implementação. Este documento registra a filosofia do QuickGate Kernel (QGK), compara com o código do Aether e define critérios para adotar seus conceitos. A organização do código continua definida pelas [regras de organização](../../RULES.md), pela [arquitetura](arquitetura.md) e pelos ADRs [002](../decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo) e [007](../decisions/decisoes.md#adr-007--composição-de-capacidades-por-sessão).

As referências a arquivos e linhas das seções 14 e 15 correspondem ao commit `b77d5ac`, que conclui o M00. As correções posteriores estão indicadas na seção 15.

## 1. Contexto e motivação

O QGK é um conceito arquitetural criado para o MagoOS, um projeto de sistema operacional voltado à modularidade e à disponibilização de capacidades sob demanda. O conceito esteve associado ao Wizz Kernel e foi explorado em versões reduzidas, como o QGK Core e o Mini-Mago. A descrição abaixo vem do autor do projeto. Não há especificação publicada no repositório.

O Aether é uma camada de compatibilidade Android em espaço de usuário sobre um sistema existente. Ele não substitui o escalonador nem controla o hardware. A pergunta deste documento é qual parte da filosofia do QGK ajuda o Aether a organizar execução, contratos Linux, componentes Android, integração com o host e isolamento, sem transformar o Aether em um kernel.

## 2. O QGK original

O QGK organiza o sistema em torno de um núcleo mínimo e de unidades especializadas de capacidade, os Gates. Sua característica central é o relacionamento entre núcleo e capacidades: como elas são descobertas, disponibilizadas, acopladas, executadas e liberadas. Ele não se reduz a uma arquitetura de plugins, a um monólito modular ou a uma organização de diretórios.

Objetivos declarados: reduzir a complexidade permanente do núcleo, evitar carregar funcionalidades sem uso, expandir sem alterar componentes existentes, encapsular responsabilidades, reduzir dependências rígidas, gerenciar explicitamente o ciclo de vida dos recursos, resolver capacidades sob demanda, preservar desempenho por políticas de ativação e reutilização, facilitar a troca de implementações e controlar o acesso. O QGK não pretende tornar tudo dinâmico. Cada capacidade recebe o grau de independência e de gerenciamento que justifica.

## 3. QuickCore

O QuickCore é o núcleo mínimo. No sistema operacional, ele reúne inicialização, memória básica, escalonamento essencial, comunicação entre componentes, chamadas fundamentais e a coordenação dos Gates. Ele não implementa as capacidades especializadas e só cresce quando uma responsabilidade é genuinamente fundamental. Ser usado por vários Gates não basta para uma função entrar no núcleo.

No Aether, o QuickCore é a autoridade fundamental do ambiente hospedado ([ADR 085](../decisions/decisoes.md#adr-085--quickcore-como-autoridade-fundamental-do-ambiente-hospedado)). Cada responsabilidade do SystemServer vai para o Aether (o QuickCore ou a autoridade de um subsistema), para o hospedeiro, para a ativação sob demanda pelo QGK ou para a omissão por contrato. As capacidades especializadas continuam nos Gates dos subsistemas, e a regra acima continua valendo para o código do `core`. O SystemServer original fica como referência diferencial no laboratório. [AET-169](../../tasks/169-quickcore-autoridade.md) · [Arquitetura do QuickCore](quickcore.md)

## 4. Gates

Um Gate é uma capacidade com identidade, contrato, dependências, recursos próprios e possíveis estados de execução, como MemoryGate, FileGate, NetworkGate ou RenderGate. No projeto original, um Gate podia ser um módulo carregável, um serviço ou um artefato `.gate`.

Atributos possíveis de um Gate: identidade, contrato público, capacidades oferecidas, dependências, requisitos de inicialização, recursos sob sua posse, requisitos de autorização, estratégia de execução, política de permanência, estratégia de encerramento e diagnóstico. São possibilidades, não uma interface obrigatória.

## 5. Gate In, Couple, Execute e Gate Out

| Etapa | Significado no QGK |
| --- | --- |
| Gate In | A solicitação entra no mecanismo de resolução. O Gate pode já estar disponível, precisar ser localizado, validado, carregado ou inicializado, estar indisponível ou ter dependências não satisfeitas. |
| Couple | Estabelece as condições para usar a capacidade: referências, dependências, recursos, contexto de execução, permissões e canais de comunicação. Não exige carregar código. |
| Execute | O Gate executa a operação dentro de seu contrato, permissões, invariantes e limites, preservando o encapsulamento. Operações frequentes usam a referência já resolvida, sem passar de novo pelo roteamento. |
| Gate Out | Encerra o acoplamento: libera recursos, atualiza estado e contadores, suspende, encerra ou mantém o Gate. Descarregar depende da política de permanência, da frequência de uso, das dependências ativas e do custo de reinicialização. |

### Aquisição assíncrona no Aether

O vocabulário de quatro etapas acima descreve o modelo de origem. Para o Aether, explicitar dois limites que podem ter duração e falhas próprias. **Gate IN → Await → Couple → Execute → Gate OUT → Free** descreve relações de posse. Cada operação usa somente as etapas que requer. Uma preparação já concluída dispensa espera. Muitos Execute podem ocorrer entre um Couple e um Gate OUT. Vários Gate OUT podem anteceder um único Free.

| Limite | Responsabilidade do dono local | Evidência para distinguir as etapas |
|---|---|---|
| Gate IN | Resolver a capacidade concreta e o escopo, validar o pedido e adquirir explicitamente uma demanda cancelável. Reusar preparação compatível ou iniciar trabalho. | Identificar ambiente, geração, consumidor, finalidade e dependências. Uma demanda pendente ainda não concede uso. |
| Await | Aguardar a condição observável do contrato, com erro, cancelamento e prazo por pedido. Revalidar condição e geração ao despertar. | Separar início, publicação e prontidão. Um processo criado, um socket aberto e uma notificação de boot provam fatos diferentes. |
| Couple | Adquirir a referência de uso do consumidor após revalidar identidade, política e dependências. Converter a demanda em posse sem intervalo em que a última referência possa desaparecer. | Cada concessão é limitada ao consumidor, escopo, direitos e geração. Resultado parcial não pode escapar. |
| Execute | Invocar diretamente a função, objeto, descritor ou proxy Android resolvido. Preservar autorização por operação, erros, ordenação e reentrada do contrato. | Contar operações em voo até a conclusão real. Uma resposta assíncrona pode precisar sobreviver à saída do solicitante. |
| Gate OUT | Retirar a demanda ou concessão individual uma vez, impedir novos usos e cancelar ou drenar o trabalho conforme a semântica contratada. | Fechar um cliente não invalida os outros. Uma continuação legítima precisa de posse própria, prazo e responsável. |
| Free | O dono revoga a geração, conclui a limpeza física e solta suas dependências quando cessarem usos, preparações e retenções válidas. | Medir separadamente último uso, fim da retenção e liberação confirmada de cada recurso. O estado persistente autorizado pode sobreviver. |

**Dependências concorrentes.** Resolver localmente os pré-requisitos obrigatórios de cada operação. A preparação pode adquirir dependências próprias antes de a capacidade pai ficar pronta. Iniciar ramos independentes em paralelo somente se não houver lock, ordem de inicialização ou efeito observável comum. Aguardar apenas os necessários, sem segurar mutex de política, thread de entrega Binder ou fila que precise executar a conclusão. Manter a interface síncrona quando o Android a exigir. Não executar callbacks externos sob o lock do dono. Recusar ciclos de espera e testar reentrada. Medir a união dos intervalos sobrepostos e o ramo que condiciona a resposta.

**Exemplo de disputa.** A e B pedem o mesmo serviço no mesmo ambiente. O dono prepara uma vez e registra duas demandas. A expira enquanto B aguarda. A sai sem cancelar B. Se o resultado chegar depois da revogação, o dono descarta os recursos da geração antiga sem publicá-los. Quando B recebe sua referência, somente B pode usá-la. Se a última demanda sair antes de Couple, cancelar o trabalho cancelável, recolher o restante e desfazer somente as aquisições dessa preparação em ordem inversa de dependência. Nunca repetir efeitos para recuperar um pedido expirado.

**Retenção.** Um serviço pode manter metadados reutilizáveis enquanto libera uma operação criptográfica, observador ou buffer. Reaquisição durante retenção exige estado íntegro e nova autorização. Após revogação irreversível, aguardar Free e criar geração nova. Em revogação de segurança, invalidar imediatamente o direito de uso, independentemente da política de cache. Preferir posse Rust, escopo léxico e RAII. Tornar explícitos os encerramentos falíveis ou que exigem aguardar confirmação, com Drop como proteção para saídas antecipadas.

A composição permanece em core/app. Os subsistemas preservam os contratos de Binder, JNI, chamadas de sistema e APIs Android. Os APKs originais não conhecem estas etapas. O caminho frequente conserva as referências resolvidas e as verificações da operação. Não há linguagem de comandos, registro global, roteador universal, executor obrigatório ou uma trait por etapa. [Auditoria por nível e testes pendentes](../../tasks/125-qgk-servicos-sob-demanda.md#auditoria-por-nível).

### Operações por demanda e por geração

A [consolidação do Core ao M05](../../tasks/130-consolidacao-qgk.md) inclui a revisão das semânticas. O vocabulário é aberto. Antes de adicionar uma operação, identificar um efeito observável que as outras não expressam, seu dono, o instante que decide uma corrida, erro, teste negativo e custo. Só implementar onde o contrato local precisar. Não há obrigação de materializar o diagrama em um enum ou passar cada chamada por um Gate.

Separar três dimensões. A geração pode estar dormente, preparando, pronta, retida, suspensa, em falha ou encerrando. Cada demanda pode estar pendente, acoplada ou encerrada. Cada execução tem seu próprio prazo e pode coexistir com outras. Um recurso pronto pode ter zero ou muitos consumidores e operações em voo. Await observa o resultado da preparação. Uma notificação apenas manda consultar novamente. Couple valida identidade, geração, direito e disponibilidade juntos. OUT encerra uma posse. Free exige ausência de trabalho, referências e dependências que ainda usem o recurso. No último OUT decidir entre liberar e reter segundo política explícita. A última demanda também pode desaparecer antes do primeiro Couple.

| Operação e escopo | Decisão concorrente e falha | Prova exigida e custo a registrar |
|---|---|---|
| Cancel · demanda pendente | Retirar somente a demanda que desistiu. Se Couple venceu, devolver a posse por OUT. Recolher preparação tardia sem publicar concessão cancelada. | Cancelar A enquanto B espera, cancelar o último e medir FDs e tempo até recolhimento. |
| Revoke · concessão ou geração | Impedir imediatamente novos usos afetados. Drenar efeitos irrevogáveis, impedir publicação tardia e sinalizar perda aos aguardantes. Repetição inócua. | Morte, perda de autorização e identificador reutilizado. Medir tempo até a primeira negativa e até Free. |
| Try · aquisição imediata | Só conceder se pronto e autorizado sem esperar, inclusive por lock. Distinguir ocupado, indisponível e negado dentro da visibilidade permitida. Evitar repetição ativa. | Disputar com outro titular e com revogação. Contar bloqueios, syscalls e alocações. |
| Retain · geração ociosa | Limitar duração e bytes. Nova demanda revalida a geração antes de impedir descarte. Invalidar antes de reutilizar se mudou política ou conteúdo. | Expiração simultânea com aquisição, pressão e revogação. Comparar bytes × tempo com custo de reconstrução evitado. |
| Trim · parte descartável | Descartar apenas dados reconstruíveis sem invalidar empréstimos ou alterar resultados. Se ocupados, reportar liberação parcial ou zero. | Operação simultânea, segunda redução e reconstrução com falha. Medir bytes devolvidos e latência posterior. |
| Inspect · observação autorizada | Ler estado já existente, dependências, titulares e métricas permitidas. Evitar iniciar serviço, renovar prazo ou expor dados de outro consumidor. Indicar se a amostra é parcial. | Consultar dormente e durante saída. Contar ativações, referências e overhead da coleta. |
| Suspend e Resume · condicionais | Quiescer só se o contrato permite preservar estado. Na retomada revalidar política, dependências e versão. Falha mantém indisponibilidade. | Revogar durante pausa, falhar ao restaurar e verificar que nenhum efeito se repete. Medir estado preservado e tempo de retomada. |
| Reset · condicional | Após falha conhecida, validar causa e recolher geração anterior. Apenas um recuperador, sem restaurar concessões antigas nem repetir comandos. | Duas tentativas concorrentes, falha persistente e resposta antiga. Medir tentativas e tempo até nova prontidão comprovada. |

**Aquisição.** Compartilhar preparação apenas entre pedidos compatíveis sob a mesma política. Cada consumidor espera independentemente. Exclusividade exige um vencedor e conflito bem definido, como em [install_context](../../src/subsystems/android/binder/domain.rs). Não confundir uma resposta Busy após tomar o mutex com Try. Em grupo, resolver o conjunto obrigatório antes da publicação, adquirir em ordem acíclica, permitir progresso concorrente dos ramos independentes e desfazer em ordem inversa apenas as posses obtidas pelo grupo. Não prometer atomicidade para efeitos externos já enviados. Testar falha no último ramo com o primeiro já compartilhado, cancelamento parcial e prazo comum. Medir tempo de parede, ramo limitante e pico de recursos.

**Drenagem.** Revoke e Free podem estar separados por entregas Binder, buffers e confirmações. [NodeHold](../../src/subsystems/android/binder/node_refs.rs) já distingue a saída de um titular das confirmações BR_* pendentes. Tratar drenagem como condição de liberação no dono. Só acrescentar uma operação pública se um consumidor precisar aguardar essa barreira separadamente. [Endpoint](../../src/subsystems/android/binder/parcel.rs) compartilha o sinal entre leitores. Largar uma cópia cancela aquela espera local. A cópia do broker pode sobreviver até mensagem ou fechamento. Esse mecanismo sozinho não cancela uma chamada já submetida.

## 6. QMAP

O QMAP indexa Gates, bibliotecas, recursos e rotas: identificador lógico, caminho, localização física, setor, tamanho, SHA-256, uso e rotas associadas. Ele evita que o núcleo procure a capacidade a cada pedido. Difere de um Service Locator por indexar e resolver rotas e recursos, além de entregar instâncias. Localização física e setores pertencem ao contexto de sistema operacional.

## 7. Gate Router

O Router identifica a operação, consulta rotas, encaminha a solicitação, pede resolução quando não há rota e evita buscas e inicializações repetidas. Ele não implementa as capacidades e não é intermediário obrigatório: uma capacidade resolvida pode ser usada diretamente quando os contratos e garantias se mantêm.

## 8. Route Finder

O Route Finder descobre como alcançar uma capacidade sem rota disponível, na inicialização ou sob demanda, e pode atualizar o QMAP. Descobrir uma capacidade, resolver sua rota, disponibilizar a implementação e executar a operação são responsabilidades distintas. Podem ficar no mesmo componente enquanto a complexidade não justificar a divisão.

## 9. Gate Manager

O Gate Manager coordena o ciclo de vida: localização de artefatos, integridade, dependências, carregamento, inicialização, acoplamento, estados, suspensão, reativação, encerramento, descarregamento e recursos associados. Ele não duplica a implementação interna dos Gates.

## 10. GatePolicy

A GatePolicy reúne regras de uso e disponibilização: identidade do solicitante, permissões, capabilities, limites de recursos, condições de inicialização e encerramento, permanência e integridade. Uma capacidade pode existir no sistema sem estar autorizada para um contexto. A política não substitui mecanismos reais de segurança e isolamento.

O exemplo original de `connect()` percorre esses componentes: o Router identifica a rede, consulta a rota, o Route Finder e o QMAP localizam a capacidade, o Gate Manager confere disponibilidade, dependências e integridade, a política autoriza, o Gate é acoplado, executa e devolve o resultado, e o acoplamento é gerenciado pela política. Com a rede já ativa, descoberta e inicialização não se repetem.

## 11. QGK Core e QGK completo

O QGK Core, associado ao Mini-Mago, concentra o necessário para disponibilizar, executar e coordenar capacidades. Uma versão completa acrescenta descoberta avançada, indexação, cache de rotas, carregamento dinâmico, dependências avançadas, ativação e suspensão, otimizações de recursos e extensibilidade em runtime. A distinção permite começar sem materializar a visão inteira.

## 12. Diferenças entre QGK e Aether

| Aspecto | QGK no MagoOS | Aether |
| --- | --- | --- |
| Privilégio | Núcleo do sistema, com controle de hardware e escalonamento. | Processo de usuário. Memória, escalonamento, arquivos e isolamento são do host. |
| Quem fornece capacidades | O próprio sistema, por Gates. | Três fontes: o Aether (execução, adaptação de ABI, contratos Linux, ponte de hardware), componentes Android originais (ART, Bionic, linker, serviços) e o host. A preferência por reaproveitar o upstream está no [ADR 001](../decisions/decisoes.md#adr-001--implementar-a-compatibilidade-da-plataforma-android). |
| Código carregado dinamicamente | Gates do próprio sistema. | Código **convidado**: ELF, DEX e bibliotecas Android. As capacidades do Aether são compostas estaticamente ([ADR 002](../decisions/decisoes.md#adr-002--módulos-rust-e-núcleo-mínimo)). |
| Mecanismos de registro existentes | QMAP do sistema. | O Android já tem os seus: `servicemanager` para serviços Binder, namespaces e configuração do linker para bibliotecas, PackageManager para componentes de apps. |
| Fronteira de confiança | O núcleo controla o código dos Gates. | O código nativo convidado roda no mesmo espaço de endereços do runner e pode ignorar qualquer abstração interna. |
| Hot paths | Syscalls do núcleo. | Syscalls emuladas, JNI, Binder, memória, renderização, áudio e sincronização, que não toleram intermediários genéricos. |

## 13. Adaptações propostas

| QGK | Equivalente no Aether | Forma em Rust | Estado |
| --- | --- | --- | --- |
| QuickCore | `core`: `app`, `constants`, `foundation`, `services`, `contracts` | Módulos. Cada grupo recebe código quando houver responsabilidade concreta ([RULES](../../RULES.md#core)). | `app` e `constants` existem. |
| Gate | Subsistema (`subsystems/<capacidade>`) ou backend de plataforma | Módulo com API pública pequena, erros e constantes próprios. | Existem `execution` e `android`. |
| Instância acoplada de um Gate | Valor dono de recursos | Tipo com RAII e consumo explícito, como `LoadedImage`. | Demonstrado (seção 15). |
| Gate In · Couple · Execute · Gate Out | Validação e resolução · carga e verificação · invocação · liberação | Estados como tipos distintos: `ElfImage` → `LoadedImage` → `call` → `release(self)`. | Demonstrado para uma biblioteca isolada. |
| Gate Router | Despacho estático | `match` sobre comandos, formatos ou números de syscall, resolvido na compilação ou uma única vez. | Despacho estático existente. Roteador em runtime não justificado. |
| Route Finder | Resolução de importações e dependências | Fronteira de resolução passada pela composição ao loader. | Primeiro consumidor na [AET-008](../../tasks/008-importacao-elf.md). |
| QMAP | Índices de artefatos e, se necessário, de capacidades da sessão | Estruturas concretas por domínio, como o `Inventory` do APK. | Inventário de APK existente. Registro de capacidades não justificado. |
| Gate Manager | Composição da sessão em `core/app` | Construção explícita, ordem de inicialização e encerramento testada. | Sessão ainda inexistente ([ADR 007](../decisions/decisoes.md#adr-007--composição-de-capacidades-por-sessão)). |
| GatePolicy | Política da sessão, aplicada pelo host | Perfil do runner no host, como App Sandbox, com testes de acesso permitido e negado ([AET-037](../../tasks/037-perfil-runner-macos.md)). | Não implementado. |

Essas equivalências são hipóteses arquiteturais. Nenhum conceito exige uma struct, trait, serviço ou módulo próprio. O Aether representa aquisição e uso por **tipos e posse**. A seção 5 explicita Await e Free para as capacidades cuja prontidão ou liberação pode ocorrer mais tarde. Em Rust, o compilador impede usar um valor depois que um método o consome, como `release(self)`, sem custo de despacho. O `Drop` libera o recurso quando o valor sai de escopo dentro do processo. Ele não cobre todos os modos de encerramento: os limites estão na seção 15.

### Escopos de capacidade

A tabela descreve a duração da posse. Os cinco níveis da AET-125 descrevem a granularidade do trabalho. Por exemplo, um serviço por sessão pode manter uma parte compartilhada e conceder recursos exclusivos por aplicativo. Um recurso não herda automaticamente o tempo de vida do processo que o criou.

**Direção.** Conforme surgirem, as capacidades serão distinguidas pelo escopo de posse. O escopo determina quem cria, quem é dono, quanto tempo vive e quem libera. Nenhum desses escopos ganha um tipo ou mecanismo antes de haver consumidor (seção 18).

| Escopo | Vida | Exemplos atuais ou previstos |
| --- | --- | --- |
| Global | Do executável, independente de sessão. Imutável ou somente leitura depois da inicialização. | Backends selecionados na compilação, tamanho de página do host, configuração da CLI. |
| Por processo | Do runner ou de outro processo convidado. Termina com o processo. | Reservas de memória, imagens carregadas, TLS e tratamento de sinais do convidado. |
| Por sessão do ambiente | Infraestrutura comum enquanto houver demanda autorizada ([ADR 031](../decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor)). | Domínio Binder, serviços do framework e autoridade do display. |
| Por execução | Posses privadas de cada app ligado à sessão. | Processo, identidade, memória, classloader, concessões e referências à cena. |
| Sob demanda | Do primeiro uso até o fim do uso ou da sessão, o que vier antes. | Backend de câmera, contexto de GPU, dispositivo de áudio. |

## 14. Auditoria da implementação atual

O quadro histórico abaixo usa as quatro etapas originais. Na leitura atual, carga síncrona pode reunir preparação e Couple, e release pode reunir Gate OUT e Free. A [auditoria da AET-125](../../tasks/125-qgk-servicos-sob-demanda.md#auditoria-por-nível) separa as seis etapas para o M05.

As seções 14 e 15 descrevem o M00 e sua consolidação. As referências ao fonte apontam às revisões históricas. A direção vigente está no [ADR 017](../decisions/decisoes.md#adr-017--cinco-pilares-físicos-e-composição-estática-do-quickcore).

Escala: **demonstrado** (comportamento exercitado por testes ou pela CLI), **parcial**, **conceitual** (apenas convenção ou documentação), **não implementado**, **desnecessário agora**, **incompatível** e **investigação futura**.

| Princípio do QGK | Estado | Evidência |
| --- | --- | --- |
| Núcleo mínimo | Parcial | O `core` tem apenas `app` e `constants` ([core/mod.rs](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/mod.rs)). Ele compõe e supervisiona, sem implementar capacidades. Não há tipo de contexto de execução. |
| Capacidades encapsuladas | Parcial | `execution` e `android` têm tipos, erros e limites próprios ([elf/error.rs](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/elf/error.rs), [`ApkError`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/android/package/mod.rs#L72)). Elas existem só em tempo de compilação, sem identidade nem estado em runtime. |
| Independência entre capacidades | Demonstrado | `execution` não importa `android`, e `android` não importa `execution`. O único ponto que liga os dois é [core/app/probe.rs:13-15](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L13-L15). O `inspect` analisa APKs sem tocar o loader, e o runner executa ELF sem conhecer ZIP. |
| Composição explícita | Demonstrado | [`probe_apk`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L70) passa os bytes extraídos a [`runner::call_image`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L83). As dependências passam por parâmetros, sem estado global. |
| Gate In | Parcial | Resolve o formato pelo conteúdo ([probe.rs:62-67](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L62-L67)), valida a imagem ([runner.rs:97](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L97)) e resolve o símbolo por GNU hash ([runner.rs:117](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L117)). Não há resolução de capacidades nem de dependências. |
| Couple | Demonstrado | [`LoadedImage::load`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/loader.rs#L51) adquire uma `Reservation` e aplica as proteções. O runner confere W^X nas regiões observadas antes de executar ([runner.rs:134-146](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L134-L146)). |
| Execute direto | Demonstrado | A assinatura da CLI chama o ponteiro resolvido. Para a assinatura mista, um adaptador estático prepara a pilha Android e chama esse mesmo endereço com `blr`. O callback recebido em x7 também é chamado diretamente. [AET-009](../../tasks/009-abi-arm64.md) |
| Gate Out | Demonstrado | [`LoadedImage::release`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/loader.rs#L136) consome a imagem. [`Reservation::release`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/macos/memory/mod.rs#L208) desmapeia e confirma com o kernel que o intervalo ficou vazio. O [`Drop`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/macos/memory/mod.rs#L236) libera nos retornos com erro dentro do processo, com os limites da seção 15. No timeout, o supervisor mata e recolhe o filho ([supervisor.rs:85-88](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/supervisor.rs#L85-L88)). |
| Ciclo de vida de bibliotecas (init e fini) | Não implementado | Escopo da [AET-068](../../tasks/068-ciclo-de-bibliotecas-elf.md). |
| Ativação sob demanda | Parcial | Cada comando executa só o que usa. `probe` com ELF não analisa ZIP, e `inspect` não reserva memória executável. Todo o código está ligado ao binário, e não há sessão. |
| Seleção de implementação por plataforma | Parcial | [platform/mod.rs:6](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/mod.rs#L6) escolhe o backend de memória na compilação. O supervisor contorna essa fachada e importa `platform::macos::process` ([supervisor.rs:14-16](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/supervisor.rs#L14-L16)). |
| QMAP de capacidades | Desnecessário agora | Há duas capacidades e um fluxo por comando. |
| Índice de artefatos | Parcial | O [`Inventory`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/android/package/mod.rs#L136) registra caminho, tamanho, offset e SHA-256 das bibliotecas, campos do QMAP original. Mas ele é descartado: [`extract_native_library`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/android/package/mod.rs#L180) analisa o ZIP de novo e descomprime a biblioteca uma segunda vez. |
| Gate Router em runtime | Conceitual | O despacho é estático: [cli/mod.rs:38-62](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/cli/mod.rs#L38-L62) por comando e [probe.rs:62](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L62) por formato. Um roteador central nos hot paths seria incompatível com as metas de desempenho. |
| Route Finder | Investigação futura | A arquitetura prevê uma "fronteira fornecida na composição" para importações. O primeiro consumidor é a AET-008. |
| Gate Manager | Não implementado | Não há componentes com ciclo de vida próprio além de um processo filho por comando. |
| GatePolicy | Não implementado | Existem apenas controles do processo: ambiente vazio, stdin nulo, saída limitada a 1 MiB e timeout ([supervisor.rs:39-70](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/supervisor.rs#L39-L70)). `Invocation::check` delimita o recorte da ABI, não autoriza nada. Isolamento de recursos depende da [AET-037](../../tasks/037-perfil-runner-macos.md). |
| Gates carregáveis (`.gate`) e extensibilidade em runtime | Incompatível | Contraria a composição estática do ADR 002. A ABI Rust não é estável, e a assinatura e o W^X do macOS restringem código carregado. Carga dinâmica no Aether é de código convidado, não de capacidades próprias. |
| Suspensão, reativação e cache de resolução | Investigação futura | Dependem de sessão e de medição ([R08](../research/registro.md)). |

## 15. Evidências encontradas no código

**O ciclo completo em um único fluxo.** [`runner::call_image`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L83-L166) percorre as quatro etapas, em ordem e com relato:

| Etapa | Código | Garantia |
| --- | --- | --- |
| Gate In | `ElfImage::parse`, `find_function` | Os bytes validados são os mesmos que serão copiados. O símbolo é procurado só na imagem validada. |
| Couple | `LoadedImage::load`, `regions`, conferência de W^X | Nenhuma página é gravável e executável ao mesmo tempo, e o kernel é consultado antes da chamada. |
| Execute | `unsafe { loaded.call(...) }` | Contrato `unsafe` documentado. A reserva permanece viva durante a chamada. |
| Gate Out | `loaded.release()` | Consome `LoadedImage`, desmapeia e confirma com o kernel. Em retorno com erro antes deste ponto, o `Drop` desmapeia sem confirmar. |

**Posse explícita.** `Reservation` é a única dona do intervalo. `release` usa `ManuallyDrop` para evitar liberação dupla ([memory/mod.rs:208-221](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/macos/memory/mod.rs#L208-L221)). O tipo [`Protection`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/macos/memory/mod.rs#L14-L21) não tem variante RWX, então W^X faz parte do contrato da plataforma.

**Limites de RAII e `Drop`.** O `Drop` roda quando o valor sai de escopo por retorno normal, por `?` ou por unwinding de panic, que é a estratégia configurada. Ele não roda quando o processo termina antes:

- sinal fatal do código convidado, como o `SIGTRAP` da [AET-003](../../tasks/003-validacao-cli.md);
- `SIGKILL` enviado pelo supervisor no timeout;
- `abort` ou `std::process::exit`;
- valor esquecido com `mem::forget`.

Nesses casos, os mapeamentos anônimos desaparecem porque o kernel desfaz o espaço de endereços do processo, não por ação do Aether. Hoje o filho não cria recursos que sobrevivam ao processo. Quando criar, como arquivos temporários, processos, portas Mach ou estado compartilhado entre sessões, a limpeza precisará ser feita pelo supervisor e testada com crash e timeout. Mesmo no caminho normal, o `Drop` de `Reservation` só verifica o `munmap` em builds de depuração. Apenas `release` confirma a liberação com o kernel. O código convidado também pode corromper o estado do processo antes de qualquer `Drop` rodar.

**Fronteiras `unsafe`.** Ficam em `platform/macos/memory` (`mmap`, `mprotect`, cópia, invalidação de cache, `munmap`, `mach_vm_region`) e em `execution/abi` e `loader` (chamada por ponteiro). Cada bloco tem um comentário `SAFETY`, e o clippy exige isso.

**Acoplamentos indevidos encontrados.**

| Ponto | Evidência | Por que é indevido |
| --- | --- | --- |
| Códigos de saída do processo no subsistema de execução | Módulo `exit` em [runner.rs:17-24](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L17-L24). Usado por [cli/inspect.rs:6](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/cli/inspect.rs#L6), [cli/mod.rs:5](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/cli/mod.rs#L5) e [probe.rs:15](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L15). | `USAGE`, `CHILD_FAILED` e `TIMEOUT` são do protocolo entre a CLI e o filho. O `inspect` é só Android, mas importa o runner de execução para saber como sair. |
| Supervisor ligado ao backend macOS | [supervisor.rs:14-16](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/supervisor.rs#L14-L16) | Contorna a seleção por capacidade de [platform/mod.rs](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/platform/mod.rs) e reexporta uma função do backend como API da aplicação. |
| Relatório textual dentro do fluxo de execução | `writeln!` ao longo de [runner.rs:94-164](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/execution/runner.rs#L94-L164) | Mistura apresentação e execução. Já registrado em [revisão da execução](../engineering/revisao-execucao.md#riscos-e-defeitos-fora-da-refatoração). Hoje o relatório é o único consumidor. |
| API pública maior que o consumo | [lib.rs:11-17](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/lib.rs#L11-L17) expõe `platform`, `execution::elf` e `execution::loader`, que a CLI não usa. | Contraria "restrinja a visibilidade ao menor conjunto de consumidores" ([RULES](../../RULES.md#rust-e-revisão-de-mudanças)). |
| Resolução refeita ([AET-071](../../tasks/071-reuso-analise-apk.md)) | O ZIP é analisado em [`inspect`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/android/package/mod.rs#L214) e de novo em [`extract_native_library`](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/subsystems/android/package/mod.rs#L190), e a biblioteca é descomprimida duas vezes. O formato é lido em uma abertura do arquivo, e o conteúdo em outra ([probe.rs:59](https://github.com/DIMAAGR/Aether/blob/5aa8afd338317baf1ca45aa453d3c177fb74bb4b/src/core/app/probe.rs#L59)). | Custo irrelevante com 2 KiB. Com bibliotecas de dezenas de MiB, dobra a descompressão. A segunda abertura não afeta a segurança, porque executa só os bytes validados. |

**Correções feitas no commit `159a00a`.** As três primeiras linhas da tabela acima foram corrigidas, e o comportamento observável foi preservado:

- [`FailureClass`](https://github.com/DIMAAGR/Aether/blob/bc22d1a97f194b3e4bc1cbe50744639f6ae352af/src/core/foundation/failure.rs) em `core/foundation` classifica a falha, e a CLI é dona dos códigos de saída ([cli/exit.rs](https://github.com/DIMAAGR/Aether/blob/bc22d1a97f194b3e4bc1cbe50744639f6ae352af/src/cli/exit.rs)). O `inspect` não importa mais o runner.
- O supervisor passa pela fachada de processos do host.
- `platform`, `execution::elf` e `execution::loader` deixaram a API pública. Isso expôs código morto, que foi removido.

O relatório textual no runner aguarda a AET-005. A resolução refeita virou a tarefa técnica [AET-071](../../tasks/071-reuso-analise-apk.md), sem marco.

## 16. Estratégia incremental

As etapas descrevem quando cada ideia pode ganhar código. Não são obrigações. Cada capacidade justifica a própria existência.

**Histórico do início do M01.** Manter núcleo pequeno, subsistemas especializados, composição explícita e posse por RAII. Três correções pequenas para os acoplamentos identificados, concluídas no commit `159a00a`:

1. **Códigos de saída.** Mover a classificação de falhas para fora de `execution`. Cada erro informa a classe da falha (entrada rejeitada ou falha do host), e a CLI converte a classe em código de saída. Essa classificação tem três consumidores (runner, probe e inspect) e cabe em `core/foundation` como "diagnóstico fundamental" ([RULES](../../RULES.md#core)).
2. **Processo do host.** Expor `platform::process` pela mesma fachada usada para `platform::memory`.
3. **Visibilidade.** Restringir a `pub(crate)` os módulos que a CLI não consome, conferindo os tipos que aparecem em assinaturas públicas.

**Durante o M01, com consumidores concretos.**

- [AET-005](../../tasks/005-suite-diferencial.md): a suíte diferencial compara resultados. Quando ela precisar de valores estruturados, separar o resultado da execução do relatório textual.
- [AET-008](../../tasks/008-importacao-elf.md): a primeira importação é o primeiro Route Finder real. Resolver a importação na carga e gravar o endereço na relocação, para que as chamadas seguintes sejam diretas. A forma da fronteira (função, trait ou tabela) é decidida com o caso real.
- [AET-068](../../tasks/068-ciclo-de-bibliotecas-elf.md): inicializadores e finalizadores são o Gate In e o Gate Out de bibliotecas convidadas. Modelar a ordem e as falhas parciais com tipos e testar a liberação.
- [AET-011](../../tasks/011-entrada-processo-elf.md) e [AET-012](../../tasks/012-bionic-e-linker.md): se o linker Android original for hospedado, ele mesmo faz a resolução de bibliotecas (Upstream First), e o Aether não deve duplicá-la.

**Marcos intermediários (M02 a M05).** A composição por sessão do [ADR 007](../decisions/decisoes.md#adr-007--composição-de-capacidades-por-sessão) é a direção principal desta fase: a sessão compõe somente os componentes que o app exige, em ordem testada, e encerra cada um com limpeza verificada. Avaliar com evidência:

- contexto de execução e sessão em `core/app`;
- ciclo de vida independente de serviços;
- inicialização no primeiro uso.

Nos syscalls do M02, despachar por tabela estática pelo número da chamada, sem registro em runtime. Para serviços Binder, partir do `servicemanager` do Android, que já indexa e resolve serviços. O papel do Aether é ligá-los aos recursos do host pela Hardware Bridge. O caso da câmera ilustra isso: o pedido chega pelo framework, o serviço Android resolve o contrato, e o Aether inicializa o backend do host (AVFoundation no macOS, outro no Windows) só quando o serviço é usado. A seção [Inicialização sob demanda](arquitetura.md#inicialização-sob-demanda) traz os critérios de medição. Investigar quais serviços o Android exige antes do primeiro uso.

**Aplicação contínua.** Pelo [ADR 069](../decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha), aplicar o QGK desde a primeira superfície do M06 e consolidar o conjunto após o M06. Considerar apenas com necessidade demonstrada:

- índice de capacidades da sessão;
- cache de resolução vinculado à revisão dos artefatos;
- suspensão de serviços ociosos, na [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md);
- seleção de backends gráficos por host.

## 17. Riscos e limitações

- **Abstração sem consumidor.** Criar Router, Manager ou Registry para espelhar o QGK adiciona indireção, estado e falhas parciais sem ganho, contrariando YAGNI e o ADR 002.
- **Custo em hot paths.** Despacho dinâmico, contagem de referências ou consulta a um índice em syscalls, JNI, Binder, memória, renderização, áudio ou sincronização pode dominar o custo. A resolução de uma capacidade e seu uso frequente são problemas diferentes: o coordenador participa da primeira operação, não das seguintes.
- **Falsa fronteira de segurança.** O código nativo convidado roda no espaço de endereços do runner e pode ler e escrever qualquer estado do processo. Um registro, um roteador ou uma política lógica dentro do processo não isola nada. Separar processos contém falhas, mas não restringe arquivos, rede ou IPC. Essas garantias dependem de mecanismos do host validados com testes de acesso permitido e negado ([segurança e recursos](../engineering/engenharia.md#segurança-e-recursos), [R06](../research/registro.md)).
- **Duplicar o upstream.** O Android já tem linker, namespaces, `servicemanager` e PackageManager. Um QMAP próprio paralelo a eles pode divergir do comportamento de referência.
- **Ativação sob demanda prematura.** Pode esconder dependências implícitas do Android, que espera certos serviços já ativos, e cria problemas de concorrência e de limpeza ([R08](../research/registro.md)).
- **Limite desta auditoria.** Ela vale para o código do M00. Repetir quando a primeira sessão ou o primeiro serviço existirem.

## 18. Critérios para introduzir abstrações

Estes oito critérios são permanentes ([ADR 008](../decisions/decisoes.md#adr-008--aplicar-o-qgk-ao-comportamento-por-posse-tipos-e-composição)). Mudá-los exige um novo registro nas decisões. Eles se aplicam ao comportamento do sistema: um diretório, módulo ou nome inspirado no QGK sem efeito sobre posse, resolução ou ciclo de vida não cumpre a filosofia.

Uma nova trait, contrato, gerenciador, índice, roteador ou política entra no código quando todas as condições se aplicam:

1. Existe um consumidor concreto em uma tarefa autorizada, ou uma fronteira real de teste ou de implementação, como um segundo backend.
2. A alternativa concreta foi considerada (função, `enum` ou parâmetro), e a abstração remove uma duplicação com a mesma semântica ou um acoplamento registrado.
3. O dono está claro pela [taxonomia](../../RULES.md), e as dependências continuam acíclicas.
4. Fora de hot paths, ou com medição que mostre custo aceitável. Seleção de implementação em tempo de compilação é a forma preferida.
5. Posse, inicialização, encerramento e falha parcial estão definidos e testados, de preferência com tipos e RAII.
6. Não duplica um mecanismo Android que o caminho upstream já fornece, como linker, namespaces, `servicemanager` ou PackageManager, sem justificativa técnica registrada.
7. Não é apresentada como garantia de segurança sem validação no host.
8. Motivo, alternativas e condição de revisão ficam registrados no ADR ou na tarefa correspondente.

## Vida útil do ambiente

O [ADR 031](../decisions/decisoes.md#adr-031--ciclo-de-vida-por-ambiente-e-por-consumidor) distingue o ambiente persistente, a sessão que o ativa e as execuções que a utilizam. As fases abaixo descrevem a posse observável em cada escopo, inclusive serviço, submódulo e recurso. Não exigem uma máquina de estados central.

| Fase | Evento e obrigação |
| --- | --- |
| Dormant | Nenhum consumidor nem trabalho pendente. Restam dados duráveis. Gate IN autentica uma nova demanda antes de dar acesso ao ambiente. |
| Activating | Gate IN inicia ou compartilha preparação compatível. Await observa dependências prontas. Couple concede uso por consumidor. Desfazer aquisições parciais em ordem inversa das dependências. |
| Active | Execute usa os contratos diretos do QuickCore. Cada chamada mantém as verificações do próprio contrato. Gate OUT retira a posse de quem sai. A última saída reavalia trabalho em voo e retenção por capacidade. |
| Cooling | Drenar operações e persistir alterações. Free solta dependências em ordem inversa quando a retenção termina. Demanda durante retenção pode reutilizar estado válido. Após iniciar revogação irreversível, aguardar o término e reativar com novas credenciais. Concluir em Dormant. |

Uma tarefa em segundo plano pode manter parte do ambiente ativa com zero janelas. Uma inscrição interna sem trabalho não pode circular entre serviços e perpetuar a sessão. Cancelamento e morte removem as posses correspondentes uma única vez. Um submódulo pode estar dormente enquanto seu serviço continua ativo. Retenção temporária conta como Cooling.

O provisionamento prepara o ambiente inicial. Instalação e atualização alteram pacotes e seus artefatos. A sessão reabre o estado do PackageManager e a execução adquire só o que precisa. Manutenção e invalidação seguem as verificações originais do ART, com artd por demanda. Preservar dados, configurações, identidades de pacote, permissões e VDEX/OAT válidos. Recriar processos, canais, handles e concessões efêmeras. Ver [prova limitada da AET-030](../../tasks/030-inicializacao-sessao.md#provisionamento-e-reabertura-do-ambiente-art).

### ART, pré-carga e processos

No [ensaio da AET-030](../../tasks/030-inicializacao-sessao.md#pré-carga-seletiva-do-systemserver), o supervisor cria um worker e o launcher inicializa o ART nesse processo. A preparação de classloaders acontece depois, sob demanda do perfil de SystemServer. Invocar os dois métodos de ZygoteInit que compõem esses classloaders não requer executar ZygoteInit.main, pré-carregar todas as classes ou manter um processo pai com heap Android.

Para aplicativos, preservar o pedido do ActivityManager e a associação entre processo, identidade, argumentos, concessões e morte. O supervisor nativo é o primeiro candidato para criar o worker. Verificar o contrato de RuntimeInit, Binder, Looper, ActivityThread.main, attach e bind antes de escolher como entregar esse pedido. O aplicativo precisa de um ART e classloader próprios. Não herdar o contexto do SystemServer nem suas permissões. Os testes atuais de classes e de entrada em attach não comprovam o lançamento completo.

Na aquisição, preferir descritores de arquivos imutáveis já verificados para JARs e dados ART válidos. O backend Darwin de dados admite mapeamentos privados de arquivo. A possibilidade de compartilhar páginas limpas depende do mesmo objeto subjacente. Um clone APFS prova reaproveitamento de armazenamento e não mede residência física. As faixas RX adaptadas para TLS seguem a publicação W^X por processo. Heap, páginas alteradas, threads, referências Binder e namespaces têm a vida útil do consumidor. Na saída, reter em disco somente estado persistente e artefatos sujeitos à validação original do ART. Comparar memória física e custo de reativação na AET-125 após o M06 com o controle headless e o perfil gráfico. Nenhum processo residente novo faz parte desta prova.

## Pedido de Activity no M05

Na [prova de sessão](../../tasks/evidencias/030-qgk.md), o supervisor de teste representa um consumidor. Gate In valida ambiente, identidade e concessão antes do uso. Await observa o registro do alocador. Couple associa o alocador à demanda gráfica autorizada. Execute mantém AMS, PackageManager e UserController como autoridades de execução, inclusive se o pedido expirar. O traço distingue destroy, processo em cache, gravações pendentes e retirada da prontidão. A ordem entre Gate OUT individual e Free compartilhado ainda exige prova com vários consumidores. A manutenção tem consumidor próprio.

A posse local e as notificações existentes bastam aqui. Introduzir registro global, política de dormência ou roteador agora exigiria decidir compartilhamento sem observar consumidores concorrentes. AET-125 medirá esses casos. O caminho de produção continua sob composição de core/app, com contratos em subsystems e primitivas do host em platforms.

## Autoridade de janelas do ambiente

O [ADR 066](../decisions/decisoes.md#adr-066--home-e-autoridade-de-janelas) fixa a autoridade em Rust antes do M06. O pedido de foco é a primeira separação local. A sessão autentica o emissor, a cena valida proprietário e ancestrais, e WindowFocus retém uma solicitação por display com camada, UID, PID e token. Uma alteração inválida não substitui a solicitação corrente. A remoção ou troca do alvo cancela a solicitação. O transporte só a consome após ligação legítima com InputFlinger e confirmação da configuração e das janelas. Submeter foco não prova sua entrega.

A implementação atual usa a composição existente e referências mantidas pela cena. Não cria registro global, processo ou thread. AET-119 ainda precisa transferir as decisões de janela hoje tomadas pelo WMS e aplicar o mesmo isolamento à geração completa de sessão, janela e display.

A [série hospedada](../../tasks/evidencias/119-ab.md) conserva a composição de WindowFocus na cena privada. O UID do produtor acompanha o pedido até a reconciliação. Uma troca de UID invalida o pedido mesmo com o mesmo PID e token. Essa checagem local não transfere a autoridade do WMS. Continuam pendentes na AET-119 as gerações de sessão, janela e display e a posse RAII em Gate In → Couple → Execute → Gate Out, incluindo revogação antes de liberar referências e tratamento de callbacks tardios. Nenhum registro global, processo ou thread de foco foi introduzido.

## Identidade e autorização por ambiente

[ADR 067](../decisions/decisoes.md#adr-067--identidade-do-ambiente-e-projeção-android) · [Grafo e provas](../research/identidade-ambiente.md). Gate In autentica solicitante, ambiente, geração e operação. A preparação verifica a classe de dados e a política aplicável. Couple restringe a concessão ao consumidor e à instalação. Execute mantém as verificações Android e a autoridade da chave. Gate Out retira a concessão e impede novas operações após revogação. O contexto durável não inclui permissões transitórias. Uma sessão Binder pronta, uma janela desenhada ou um registro de login salvo não conferem acesso CE.

### Prontidão por consumidor no M05

Nos [controles hospedados](../../tasks/evidencias/130-controls.tsv), a fase 1000 ocorreu até com o usuário bloqueado. Await deve observar a condição exigida pelo consumidor. Consultar a fase não concede identidade, armazenamento ou autorização para executar o APK.

Em áudio, Inspect de portas e patches lê a topologia sem abrir hardware. A consulta checkService dispensa esperar pela publicação, mas o transporte Binder pode bloquear. Portanto ela sozinha não satisfaz Try com garantia de retorno imediato. O cliente mantém a referência a AudioManager por RAII depois do systemReady autenticado. Essa posse termina com o cliente e não justifica Retain ocioso. A retirada da assinatura de um consumidor de bateria preserva os demais até a última liberação. [Testes e custos por dono](../../tasks/130-consolidacao-qgk.md).

### Espera e revogação do display

O compositor aguarda o Binder e o fechamento do canal da concessão na mesma chamada nativa. A referência ao leitor mantém somente o descritor de leitura. O escritor continua exclusivo do dono. O fechamento é um evento de revogação para o display e uma falha para o fluxo de notificações de energia. O contrato do consumidor determina a diferença.

Depois de acordar, consultar a configuração sob a trava do dono antes de publicar. Ao perder a concessão, retirar a observação do EOF persistente e limpar quadros, cena, canais e foco. Durante uma falha de notificação ou entre revogação e saída do endpoint ainda há espera limitada. O acesso Binder continua sujeito à política. O [ensaio do compositor](../../tasks/130-consolidacao-qgk.md#compositor--espera-por-revogação) cobre esse recorte da AET-119. Permanecem a autoridade do WMS e a transferência pendente do isolamento por geração.


### Definição de produto e preparação física

Na [AET-130](../../tasks/evidencias/130-wallpaper.md), definir compatibilidade com o protocolo de janelas não exige criar papel de parede. O produto declara suas capacidades antes do início do SystemServer. Um serviço ausente não pode gerar uma dependência de desenho. Quando presente, o contrato completo permanece obrigatório. A resolução estática evita alocar um observador para uma condição impossível.

No [supervisor](../../tasks/130-consolidacao-qgk.md#core--aquisição-agrupada-do-filho-e-dos-dois-leitores) a composição adquire o filho e aguarda os dois leitores independentemente na mesma fila. As referências e o kqueue duram uma chamada. Os controles de teste que observam o prazo de um terceiro consumidor pertencem à prova e devem ser medidos separadamente da execução do aplicativo.

### Preparação concorrente da política de áudio

No [experimento do M05](../../tasks/130-consolidacao-qgk.md#política-de-áudio-e-reposição-de-armazenamento), a demanda do perfil do SystemServer existe antes da primeira consulta Binder. A integração do display fornece um ponto de preparação concorrente nesse ensaio. A publicação no manager, a aquisição autorizada pelo consumidor e o início de reprodução continuam fatos distintos. O serviço mantém sua posse local e as chamadas seguem pelos proxies originais. A retirada libera callbacks, encerra o serviço e verifica a revogação. A dependência física de áudio permanece dormente. Transferir o gatilho para a composição em core/app requer expressar a demanda do perfil sem interpretar mensagens de log.

### Prazo do resultado e retirada pelo consumidor

Na [prova de propriedades](../../tasks/130-consolidacao-qgk.md#espera-concorrente-pelo-resultado-de-propriedades), o leitor verifica a resposta e EOF no orçamento da aquisição. Uma continuação guarda o resultado concluído até a consulta do consumidor. O consumidor pode chegar depois do prazo sem prolongar a operação. O canal já foi liberado nesse ponto. Essa distinção cabe no Future local e no escopo dos descritores.

### Publicação de janelas e aquisição seletiva no M05

[WindowAuthority](../../src/subsystems/android/display/window_authority.rs) pertence à composição de um display privado. A sessão autentica o produtor no transporte. A autoridade prepara a troca de canais por camada e retém apenas as trincas diferentes da posse anterior. Uma camada sem canal não mantém uma entrada vazia. A validação de proprietário e ancestralidade ocorre mesmo quando a trinca coincide. Em falha as novas referências caem por RAII. Após aceitação, reconciliar foco antes de devolver canais substituídos. A retirada do display invalida foco e cena antes de largar as referências.

Cada publicação lógica para entrada conserva uma Arc da lista entregue. A confirmação vale para a configuração e a mesma geração da lista. Se a cena muda A → B → A, a confirmação antiga não vale para a lista reconstruída. Reaplicar o mesmo conteúdo sem alteração intermediária ou retirar camada não relacionada preserva a geração. Uma nova referência não é necessária por despacho. O compositor ainda possui buffers, callbacks e transporte. ATMS e WMS continuam responsáveis por tarefas e política de posicionamento. A geração da lista não substitui geração de sessão nem autentica o emissor.

No cliente shell, a mesma distinção entre definição e aquisição retira FrameworkProbe quando o ponto de entrada é InstallActivityProbe. O receptor de instalação usa services.jar apenas em install. A reabertura usa a API Binder do framework e não publica esse JAR no cliente. A autoridade do SystemServer conserva seu próprio classpath.

### Consulta e abertura gráfica

Na [AET-125](../../tasks/125-qgk-servicos-sob-demanda.md#frente-de-consulta-do-pacote-gráfico), a preparação do cliente Binder tem um consumidor conhecido e não requer janela. O cliente sob UID shell consulta o signatário e o componente bloqueado. O supervisor possui o processo e seu canal privado em um escopo de limpeza, inclusive se outro serviço falhar durante a preparação. O pedido ao armazenamento entra na fila após o callback do serviço. O acoplamento ao aviso de boot só ocorre após o servidor comprovar vold, fase 600 e idle. A confirmação do usuário, do componente, do UID e da assinatura precede o pedido ao AMS. A autorização do Core e a admissão do armazenamento continuam independentes. A conclusão do cliente encerra a posse antes do fim da sessão.

### Abertura direta do Activity Probe

No [perfil direto](../../tasks/evidencias/130-lab/README.md) o pedido pertence ao ambiente. A shell verifica o signatário e observa a indisponibilidade da Activity protegida. A fila do armazenamento e a fila principal têm condições de prontidão distintas. O supervisor solicita a avaliação de ociosidade pelo framework. A notificação de boot só acorda o interessado. AMS e PMS continuam decidindo se o usuário e o componente estão disponíveis. A Activity entra por Intent explícito. A saída aguarda as cópias protegidas e a retirada de prontidão.

A oferta Binder é evidência de publicação tentada. O primeiro despacho aceito pelo transporte por origem, destino e operação demonstra uso do canal. Nenhum deles comprova autorização pelo método, uso local em Java ou posse de todas as dependências internas. Para o armazenamento, o perfil fechado sem player pode resolver diretamente a fábrica local de codecs já utilizada como fallback. A descoberta de codecs continua antecipada pelo próprio StorageManagerService. Adiar a configuração de transcodificação exige identificar o primeiro consumidor e invalidar o resultado quando mudar o inventário.

Cada display possui as conexões de SurfaceSession. A conexão valida nó monotônico, PID e UID antes da criação. A liberação de um cliente conserva referências SurfaceControl independentes. Revogar a autoridade impede nova conexão naquela instância. Faltam a ligação à geração de processo, a autoridade de posicionamento e a prova com dois APKs distintos no mesmo ambiente.

## Aquisição por aplicativo na segunda campanha

[ADR 073](../decisions/decisoes.md#adr-073--execução-por-aplicativo) · [Plano operacional](../research/consolidacao-pos-m06.md). Critérios para os donos existentes. Aplicar somente a recursos com aquisição, custo, compartilhamento ou retirada independentes.

A definição estática não reserva recursos. A resolução escolhe o contrato e as dependências da operação. Gate IN solicita preparação apenas dessas dependências, após conferir se o pedido pode iniciá-la. Await observa prontidão ou erro por evento com prazo, sem consumir uma thread por espera. Uma capacidade pronta pode estar desacoplada. Gate Couple revalida autorização, geração e disponibilidade antes de conceder posse, inclusive no caminho rápido. Execute usa uma chamada direta enquanto vigorar a concessão. Um consumidor pode permanecer acoplado e ocioso. OUT encerra a posse local. Free libera a infraestrutura física após cessarem concessões, trabalho em voo e retenção válida. Dormência conserva apenas o estado necessário para nova aquisição autorizada.

| Operação adicional | Invariante e falha a exercitar |
| --- | --- |
| Try e Cancel | Try retorna imediatamente se indisponível. Cancel retira apenas a espera pendente. Na corrida com Couple, há um único vencedor e nenhuma concessão órfã. |
| Revoke | Invalidar antes de drenar. Recusar uso e callbacks antigos, inclusive após nova geração. Falha compartilhada acorda todos os dependentes afetados. |
| Retain e Trim | Retenção limitada por bytes, prazo e ganho medido, sem guardar autorização. Pressão remove caches dispensáveis sem invalidar trabalho em voo. |
| Suspend e Resume | Só suspender recursos compatíveis com suas obrigações. Revalidar disponibilidade e autorização na retomada, inclusive se houve bloqueio durante a pausa. |
| Reset e Inspect | Recuperar somente após validar causa e limpar geração anterior. Consultar estado e contadores sem abrir dispositivo, criar processo ou provocar preparação. |

Core admite a operação. Ambiente possui identidade, volumes e política. Serviço preserva o contrato. Subgate isola uma capacidade com vida independente. Recurso possui o handle por RAII. Consumidor detém a concessão. Contexto do app vincula pacote, processo, tarefa e geração. Exemplo de teste no M06, uma consulta ao display pode coexistir com compositor ativo e canal de entrada ainda dormente. Nenhum IN adquire toda a árvore.

Preparar ramos independentes concorrentemente, compartilhar trabalho compatível com a mesma política e manter posse por consumidor. Em exclusividade, ordenar disputa e testar prazo e cancelamento. Em grupo, ordenar aquisições e desfazer em ordem inversa só o que a tentativa adquiriu. Exercitar dois consumidores, perda de um, falha parcial, último OUT, pressão e reativação. Medir custo de espera, caminho rápido, retenção e liberação contra chamada direta. Conservar tipos estáticos e composição local. Rejeitar roteador universal e política global de ativação.

### Concessões e observações após M06

[ADR 076](../decisions/decisoes.md#adr-076--consolidação-obrigatória-entre-m06-e-a-expansão-de-aplicativos) · [Evidência da primeira frente](../../tasks/evidencias/043/README.md)

| Dono | Implementação observável | Prova que falta |
|---|---|---|
| QuickCore e ambiente | Abertura exclusiva do volume e admissão vinculada ao diretório pelo Core. A leitura da identidade consulta o inode em cada aquisição. | Compartilhamento autorizado no mesmo ambiente e retirada independente em dois apps. |
| Processo e serviço | A sessão solicita o processo. Await observa linha completa ou saída. A fila Darwin pertence à espera pendente e só existe depois do primeiro EOF. Timeout libera a fila local. O supervisor continua dono do processo. | O sinal de prontidão por contrato ainda passa por logs em vários serviços. Medir o custo de avisos em canais movimentados. |
| Submódulo e recurso | Uma consulta de identidade usa buffer local e chamada direta. Uma janela só oferece entrada ao produtor ainda apto a submeter e com foco. A morte retira direitos do produtor enquanto a referência de controle pode permanecer no WMS. | Separar decisão de tarefas, configuração e tokens de ATMS/WMS. Medir a retenção de endpoints até o último ACK. |
| Aplicativo e consumidor | A fila é liberada inclusive em erro. Uma espera que vence não consome o sinal de outra espera. Desacoplar o último consumidor pode anteceder o descarte de referências em voo. | Provar cancelamento agrupado, concorrência, revogação por geração, novos pedidos após falha e liberação do último consumidor no mesmo ambiente. |

Não propagar Retain de um serviço para todos os subgates. Exigir orçamento, prazo e invalidação por identidade. Try e Inspect devem preservar a inatividade. Para Suspend, Resume, Trim ou Reset exigir um estado recuperável real, validação da geração e teste de erro antes de introduzir política. A espera local isolada não demonstra essas operações sobre o ambiente.

### Escopo de foco do compositor

Na [AET-119](../../tasks/119-substituicao-seletiva-componentes.md#aquisição-de-entrada-por-transação-de-foco), a supervisão da vida de window pertence ao display. O envio de foco adquire inputflinger pelo ServiceManager somente quando há pedido pendente e o listener do proprietário confirmou a cena daquela geração. A referência local é liberada por RAII após a entrega ao transporte ou em erro. Um erro consome o pedido sem conceder foco. A próxima tentativa exige novo pedido legítimo. Não há consulta a cada evento de entrada. A transferência completa do WMS e o custo de alternar foco frequentemente continuam em avaliação.

### Autoridade antes dos workers

[ADR 077](../decisions/decisoes.md#adr-077--autoridade-do-quickcore-por-operação) · [Inventário e evidências](../../tasks/evidencias/125/README.md)

A aquisição começa no QuickCore com a identidade da sessão e o código instalado verificado. A resposta privada associa a seleção ao consumidor. Await aceita um aviso do produtor apenas como motivo para rever as condições. Couple exige o recibo da geração, o escopo de DE e CE e a autorização atual. Execute usa chamadas diretas. A perda de armazenamento retira o direito de continuar. OUT e Free distinguem a retirada do consumidor do recolhimento pelo supervisor.

No display, registrar o listener autenticado antes de associar foco. O ACK identifica a geração exata da cena. O primeiro pedido confirmado adquire a supervisão da morte de window e cada envio adquire inputflinger. O aviso de boot preserva o contrato Android sem conceder foco. Morte do WMS revoga a entrada. A perda do último listener cancela o foco. A entrega de buffers continua separada.

### Despacho da Activity visual

O [despacho observado](../../tasks/evidencias/125/counter-da3e217c64.jsonl) separa três decisões. O receptor de USER_UNLOCKED acorda o cliente assinado. O cliente verifica novamente o usuário, o UID, a assinatura e a Activity. O Core revalida proprietário, geração, seletor e vínculo do arquivo antes de permitir a solicitação a AMS. O supervisor do Zygote ainda precisa de sequência, identidade, código, DE, CE e recibo vivo para admitir o worker. A retirada do privilégio de inicialização via boot_completed continua verificável no encerramento. O perfil sem janela conserva a ordem de referência.

### Vínculo, finalização e retirada

O catálogo de cada instalação verifica a seleção estática do launcher pelo QuickCore. Resolver um nome não inicia o Android, não abre dados CE e não concede permissão de execução. A política mutável de visibilidade e admissão permanece no provedor Android. A oferta de um serviço no domínio da sessão é um motivo para adquirir o Binder real. Nenhum nome publicado constitui autorização.

Na [janela interativa](../../tasks/evidencias/125/counter-ddb154de53.jsonl), o Core conserva o descritor do código instalado, o volume e o canal privado da solicitação. O supervisor vincula o filho admitido a uma geração após o spawn. A autorização de finish exige o mesmo vínculo, uma única vez e com o ambiente ainda válido. O ATMS valida a Activity retomada e executa finishIfPossible. O supervisor verifica os callbacks reais antes de emitir o recibo de destruição. EOF ou ordem incorreta impedem sucesso. O protocolo usa três trocas curtas com o Core, sem thread, registro global ou consulta por quadro. A retirada também exige persistência e coleta independente dos processos. A autoridade sobre a pilha de Activities, a colocação de janelas e a disponibilidade do usuário continua parcial.

## QGK para dados, buffers, alocações e caches

[ADR 111](../decisions/decisoes.md#adr-111--qgk-para-dados-buffers-streaming-zip-e-metadados-verificados) · [AET-206](../../tasks/206-recuperacao-desempenho.md)

Os mesmos princípios do QuickGate Kernel valem para **dados e memória**, não apenas para processos e serviços: pagar somente pelo dado necessário, pelo tempo em que ele é necessário, com identidade verificada e liberação explícita. Antes de materializar um buffer, APK, cache ou estrutura de metadados, conferir:

1. **Materialização vs empréstimo vs streaming.** É obrigatório carregar o arquivo inteiro em `Vec<u8>`? Para hash, CRC, Adler-32, inspeção de DEX ou leitura de bibliotecas não executáveis, preferir streaming em buffer fixo de 64 KiB (`sha256_stream_hex`, `read_stream`, `DexStream`). Para ler apenas `AndroidManifest.xml` ou `APK Sig Block 42`, usar `ZipArchive::peek` ou `apk_sig_block_from_file` (limite 1 MiB).
2. **Pré-alocação exata.** Quando a materialização for indispensável, usar `Vec::with_capacity` limitado ao tamanho real validado (ou `entry.size` / `limit`), evitando dobramentos (`finish_grow`) em `Malloc Large`.
3. **Passe único e reuso autorizado.** Dentro da mesma operação de lançamento, um mesmo APK não deve ser relido, descomprimido ou re-hasheado em múltiplas camadas (`Environment::implied`, `selection`, `verify_admitted`, `resolve_locked`, `signing_info`). Propagar `(bytes, inventory, digest)` já verificados enquanto o digest continuar vinculado ao mesmo arquivo imutável.
4. **Identidade e segurança de cache.** Um cache de metadados derivados (como `apksig-v1`) nunca substitui a verificação criptográfica de conteúdo: a chave inclui versão do verificador (`APKSIG`), SHA-256 exato dos bytes e categoria (`verified` vs `storage-v1`, nunca promovida). Armazenar em diretório privado `0700` / arquivos `0600` com `O_NOFOLLOW`, fora do sandbox do aplicativo convidado.
5. **Tempo de vida, retenção e descarte.** Liberar buffers pesados assim que seu consumidor imediato concluir (`drop(bytes)` após extrair metadados necessários em `regime::quickcore`). Em `OnceLock` de processo (`platform_manifest`, `resolve_optional_libraries_cached`), reter somente metadados compactos (`< 1 KiB` a poucos KiB), jamais o APK bruto.
6. **Invalidação e limite.** Todo cache persistente ou em memória precisa de tamanho máximo explícito, validação de integridade na leitura e falha fechada diante de adulteração, permissão frouxa ou symlink.
7. **Pressão de memória e processos residentes.** Sob `Warning`/`Critical`, liberar recursos opcionais (ex.: vizinho ocioso sem janela). Processos residentes de infraestrutura (`check-policy`, `vold`, `servicemanager`, `graphics-allocator`, `angle_display`) só saem via Gate OUT quando não houver consumidor ativo nem dependência implícita do protocolo Android.
