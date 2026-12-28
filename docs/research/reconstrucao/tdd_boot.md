# AET-245 · Expiração na troca de boot e leituras do host

28/12/2026, sobre 65211e2d. macOS 27.0 arm64, rustc 1.100.1, SDK 27.0. A ativação inicial em [v1](tdd_ativacao_perfil.md) conferia duração e relógio de parede. Uma troca de boot simulada com os mesmos tempos permitia consumir a reserva. A v2, ainda interna à campanha, acrescenta 16 bytes ao fim do registro de 74 bytes. Não aceita identificador nulo. Um boot diferente expira a reserva sob o lock. Versão desconhecida, inclusive o protótipo v1, é recusada e não é reinterpretada ou sobrescrita silenciosamente. A reversão exige cancelar a reserva antes de trocar de versão.

O [XNU](https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/kern/kern_sysctl.c) registra `kern.bootsessionuuid` como string. [sysctlbyname](https://developer.apple.com/documentation/kernel/1387446-sysctlbyname) devolve o tamanho efetivo. O adaptador usa o buffer do chamador e exige comprimento exato antes de interpretar a resposta. Verificamos o layout local de `xsw_usage` em `sys/sysctl.h` do SDK. O identificador fica na reserva privada. A exportação do perfil não o recebe.

O total físico deste Mac e o identificador de inicialização têm uma célula independente por processo. Corridas de inicialização podem consultar mais de uma vez. Erro não ocupa a célula. Pressão e swap continuam com leitura atual a cada pedido. A proteção é específica para o host do perfil, não pressupõe RAM imutável em novos backends.

| ID | Red | Green | Refactor | Biblioteca |
|---|---|---|---|---|
| P245-BOOT | 164616.XFNvOY3d, Some(Trace) após mudar só o boot | 164625.LqGx4VIT | 164803.jYAAzq0M | 165030.ppjQaQLA |
| P245-SYS | 164640.l6Pwws6I, sem leitura disponível | 164708.XAILCcVl | 164803.10dsZVzR | 164900.w0aNrKJG |
| P245-CONST | 164726.M4yuGfxu, terceira consulta repetia o sucesso | 164731.7C2zvc3Z | 164804.enqCXTAl | 165030.NtSoJp9P |

Logs privados `run-20261228-*`. Red 101, demais zero, cada seleção com um único teste. P245-BOOT repetiu o harness de ativação ajustando os números das linhas de entropy. Os outros controles usaram um módulo sysctl importado por path em arquivo temporário, rustc --test --edition 2024 com telemetry e libc do produto. 164657.bHCvrMOa falhou ao compilar diretamente como raiz devido a pub(super). Corrigido o contexto no harness. Em Cargo use `python3 -B tools/architecture/focused.py ID` pelo coletor. A compilação de P245-SYS, com 12 avisos incluindo o import em preparação da composição, também forneceu o binário para os dois nomes exatos dos demais casos.

P245-SYS consultou o host, exigiu a forma UUID com NUL, recusou tamanhos incorretos e cada posição sintética corrompida. P245-CONST injetou uma interrupção seguida de sucesso e demonstrou duas consultas para três chamadas sequenciais. Sem reinicialização física, troca simulada de boot e sem medição de latência. O controle não autentica o operador nem habilita coleta sozinho.
