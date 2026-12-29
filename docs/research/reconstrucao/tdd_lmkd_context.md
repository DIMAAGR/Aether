# AET-249 · Leituras indiretas de propriedades do LMKD

29/12/2026, base edb8dc45. [Revisão anterior](revisao_lmkd_state.md). `supervision::serve` e `clients::command` em UPDATE_PROPERTIES chegam a `Service::load_settings`. As seis invocações de `setting!` consultam seis chaves dinâmicas diferentes. Há até seis consultas distintas da imagem quando o valor anterior não se aplica e mais a chave única ro.lmk.log_stats. A consulta sys.boot_completed é feita fora da carga conforme a política de inicialização. Não remover pedidos distintos nem gravar um cache de autorização.

Uma consulta com leitor obtém pid, resolve PropertyInfo por componentes, pergunta a Domain::permits pelos direitos de arquivo e, se permitido, PropertyReader::get resolve novamente o mesmo contexto para abrir a área. O leitor guarda o índice imutável da sessão, não o valor. O acesso a bytes mutáveis tem protocolo próprio de até oito tentativas, com conferência de serial. A solução deve vincular a verificação ao contexto realmente aberto. Obter a identidade uma vez por carga síncrona, sem retê-la na sessão, e repetir autorização por chave e por recarga. Sem leitor, não iniciar trabalho de identidade. Manter get para await_power e checked_value com distinção de erros. Nenhuma opção nova em Settings.

[LMKD r1](https://android.googlesource.com/platform/system/memory/lmkd/+/android-15.0.0_r1/lmkd.cpp#133) usa o padrão dinâmico sobre a imagem nas linhas 4187–4228. [libcutils](https://android.googlesource.com/platform/system/core/+/android-15.0.0_r1/libcutils/properties.cpp#53) usa strtoimax em base automática com intervalo do tipo, diferente de [libbase](https://android.googlesource.com/platform/system/libbase/+/android-15.0.0_r1/include/android-base/parseint.h). A implementação local já rejeita texto residual e mantém a precedência com busca tardia da imagem. Não importar a aceitação parcial da libc nem mudar a gramática Java. O sinal após o prefixo hexadecimal era interpretado de novo. A negação de i64::MIN pode causar pânico com verificação de overflow. Aplicar a regra local de texto completo, sinal único, octal, decimal e hexadecimal com intervalo de i32. A leitura das fontes não substitui um diferencial em Android.

1. R249-LCX1. Custos com todas as dinâmicas aceitas e com todas ausentes. Verificar cada chave, chamadas de resolução, permissões, área aberta e identidade. Um segundo carregamento vê as mudanças. Incluir leitor ausente.
2. R249-LCX2. Controle com veto, erro da autoridade, contexto inexistente e falha transitória da leitura. Não abrir nem decodificar sob negativa, não compartilhar autorização, não resolver quando repetir apenas os bytes. A consulta sem política continua disponível para o próprio supervisor.
3. R249-LCX3. Sinal indevido no prefixo, limites assinados, overflow, octal válido, chave de imagem alternativa e valor padrão. Conferir em processo isolado. Se houver regressão no número de autorizações, na precedência ou nas leituras, reverter conjuntamente o adaptador e o leitor e manter os controles.
## Custo por tentativa de leitura

R249-LCX4. A área é relida por inteiro caso mude o serial, seguida de verificação do registro. A tentativa não precisa de um novo vetor se a seguinte exigir novamente uma leitura completa bem-sucedida antes de consultar qualquer byte. Medir com um registro instável por oito tentativas, um valor que muda entre leituras e estabiliza e uma propriedade ausente. Não armazenar valor, área ou decisão entre chaves nem entre cargas. Não reduzir o número de leituras ou alterar os erros do leitor estrito. A montagem anterior de PRP2 usa uma tentativa e deve continuar distinguindo instabilidade de ausência.
## Observações e decisão

Mac ARM64 em macOS 27.0, rustc 1.100.1 e Python 3.11.6. Recibos `run-20261229-` de processos independentes. O leitor usa um índice sintético que conta as resoluções, com política e abertura de área simuladas em LCX1/2. O contador de PID mede chamadas Rust ao adaptador, sem concluir que cada uma faria uma transição para o kernel. LCX4 usa arquivo local temporário, registro com serial alterado, leitura curta, propriedade ausente e marca de escrita em curso, com contagem de alocações e bytes pedidos.

| Controle | Red | Green | Refactor |
|---|---|---|---|
| LCX1 | 072049.3VSC2aXs | 072121.cU2RHWye | 072325.0fXbqJXn |
| LCX2 | 072051.7oQ1zO4k | 072122.Uag6vX4C | 072326.DAVJ3e8b |
| LCX3 | 072051.4eM5vqG3 | 072123.iQ7tT034 | 072327.muNuFZMw |
| LCX4 | 072234.iwFldpXf | 072303.XkkdVCmg | 072327.JRWsNfCu |

* LCX1. Com seis dinâmicas válidas e log_stats, PID de 7 para 1, resoluções de 14 para 7, preservadas 7 autorizações, aberturas e leituras. Em seguida o mesmo leitor consultou 13 chaves na carga sem valores dinâmicos e voltou a 7. Sem leitor o adaptador não obteve identidade nem fez I/O.
* LCX2. PID de 10 para 1 e resoluções de 17 para 10. Mesmas 9 decisões, 7 aberturas e 8 leituras com a repetição controlada. Contexto ausente, veto e erro da autoridade não abrem área. A consulta direta do supervisor fica independente.
* LCX3. Uma dupla inversão com prefixo hexadecimal interrompia o piloto por overflow. A magnitude limitada a u32 é convertida para i64 antes do sinal e da verificação de i32. Não ativar a propriedade da imagem se a dinâmica for válida. O Android de referência aceita prefixos numéricos com texto residual que o leitor local recusa. Esta diferença anterior continua aberta.
* LCX4. Para oito leituras instáveis a contagem de alocações caiu de 8 para 1. Na transição até valor estável foram 3 para 2 contando a string e na ausência permaneceu 1. Sem realocação. Leituras curtas repetidas não voltam a interpretar bytes antigos. O leitor ainda busca a área por inteiro a cada tentativa. Sem cache entre chamadas. A rotina singular `value` permanece como entrada de uma tentativa para os testes existentes.

LMK4 072327.zgm1HgNQ, LMK10 072328.oASicNzN e PRP2 072328.MG3NLXzh passaram. A montagem do construtor continua exigindo nove permissões, oito leituras e uma consulta de boot. A inspeção estática da série de chamadas não contou uma expansão automática da macro `setting!`. Não executamos monitor, processo convidado ou ação de memória baixa.
