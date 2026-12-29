# AET-252 · T17 apresentação de permissões

400d877a, antes da alteração. [Plano](plano_host.md) e [duplicações](duplicacoes.md). O Display de SegmentFlags em src/subsystems/execution/elf/mod.rs:229 e o de ObservedProtection em src/platforms/macos/memory/protection.rs:40 escolhem três caracteres e compõem a apresentação. A decisão de admissibilidade continua em ELF. O mapeamento da enumeração Protection pertence a Mach. Region::fmt (87) usa effective_protection antes de delegar. Não mover política de acesso, alterar MAP_JIT, criar conversão entre os tipos ou interpretar observação como autorização. A única responsabilidade de shared é escolher uma das oito grafias estáticas.

* R252-T171. Contar operações sobre um destino de fmt fixo para as oito triplas e dois tipos. Exigir uma entrega de três bytes sem alocação por valor. Verificar propagação do erro de escrita.
* R252-T172. Conferir o texto de Region com e sem a marca JIT em testemunha sintética. O valor cru permanece visível separadamente e o predicado de W^X efetivo mantém o contrato anterior. Sem mapear ou executar memória.
* R252-T173. Formatação independente dos donos, sem importar ABI, host ou subsistema. Os pilotos de headers, execução ELF, admissão e memória devem continuar montando os mesmos arquivos de produção. Reverter ambos os consumidores e a apresentação juntos. Sem nova configuração.
## Evidências

Em macOS 27.0 arm64 com rustc 1.100.1 e Python 3.11.6, prefixo local run-20261229-. T171 antes 035622.T6Sf5mKE registrou três chamadas ao destino na primeira grafia. T172 confirmou o tratamento de JIT em 035623.fZrGb6sh. T173 recusou a ausência de apresentação comum em 035623.BPyva3la. Green em 035647.ph9q0EH8, 035647.UeddRhnN e 035648.GjQHA1GM. Uma entrega por tripla, sem alocação nova, com propagação da falha do destino. As três posições da tabela seguem r, w, x sem depender da numeração de bits de Mach ou ELF.

Conferidos novamente MAP3 e MAP4 em 035648.H9WdqN9p e 035648.zDb4KmcL. R241-ELF1 e 2 em 035648.81kxgP9B e 035649.910aVgUT. R243-ELF1 e 2 em 035650.v0sVzGcr e 035650.tC4Pbcxs. NA1 e 2 foram inicialmente encaminhados por engano ao seletor Rust em 035741.lOvzZ0wQ e 035741.JFfOIuOE. Ambos recusados sem execução. Pelo seletor Python correto passaram em 035857.Hyx6UleB e 035901.UTwEJmmW. O [registro conjunto](metodos_400d877a.md) separa compilação, pilotos e inventário.
