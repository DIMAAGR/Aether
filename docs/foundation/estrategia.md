# Estratégia técnica do Aether

O Aether é infraestrutura de compatibilidade Android para usuários, desenvolvedores e outras ferramentas. Seu primeiro ponto de entrada é a CLI no macOS Apple Silicon. O objetivo de longo prazo é que o mesmo motor permita abrir apps em janelas do desktop, executar testes headless e integrar ferramentas Android a sessões de desenvolvimento.

As prioridades são **compatibilidade comportamental, segurança verificável e experiência de desenvolvimento**. Desempenho e eficiência são resultados a medir. A [matriz do ecossistema](../research/ecosystem/matriz.md) reúne análise de código e relatos upstream. A [matriz do Aether](../compatibility/matriz.md) registra as capacidades do projeto e suas evidências.

## Diferenciais e critérios de sucesso

| Pilar | O que demonstrar |
| --- | --- |
| Compatibilidade | Executar a mesma fixture ou APK original no Android de referência e no Aether. Comparar retorno, erros, efeitos, callbacks e interação por contrato. |
| Desempenho | Medir latência de inicialização, execução ARM64, IPC e frame time com cargas equivalentes. |
| Eficiência | Medir memória e CPU no processo do app e nos auxiliares. Mostrar o efeito de carregar um serviço somente quando necessário. |
| Segurança | Exercitar permissões Android e restrições reais do Mac. Duas sessões devem demonstrar separação de dados, identidade, descritores, rede e IPC conforme a política configurada. |
| Portabilidade | Reusar contratos e fixtures em backends distintos, com diferenças de comportamento registradas. Windows entra depois do fluxo validado no Mac. |
| Manutenibilidade | Evoluir contratos com testes localizados e dependências acíclicas. Em um porte upstream, registrar patches e demonstrar atualização reproduzível. |
| Experiência desktop | Uma Activity de teste recebe foco, entrada e mudanças de escala e encerra a sessão ao fechar a janela, conforme o fluxo previsto. |
| Desenvolvimento | Num perfil opt-in, demonstrar instalação, execução, logs, reset e depuração de uma fixture com ferramentas conhecidas. |
| Extensibilidade | Um consumidor externo consegue iniciar, observar e encerrar uma sessão pelo ponto de entrada documentado. A CLI é o primeiro ponto de integração. |
| Diagnóstico | Associar uma falha à etapa e ao contrato afetados, com evidência reproduzível e distinção entre inspeção e execução observada. |

## Oportunidades observadas no ecossistema

| Projeto | Evidência revisada | Pergunta a responder no Aether |
| --- | --- | --- |
| Mac.apk | Executa trechos ARM64 no Mac e usa conversão DEX para HotSpot. A política publicada informa que código nativo do app pode acessar recursos com as permissões do usuário hospedeiro. | Qual recorte de execução direta funciona sob restrições do Mac e com que fidelidade de ART e JNI? [Política de segurança](https://github.com/kksimp/Mac.apk/blob/8e35b3ae61872b1c180381ec1c80ee422ce33553/SECURITY.md) |
| Droidless | Usa runtime Rust próprio, testes headless determinísticos e controles AppKit. | Quanto reaproveitamento do AOSP amplia a fidelidade por contrato e qual é o custo de integração? |
| Gesher | Porta ART e adapta serviços, IPC e integração para Windows. A cópia auditada tem AppContainer experimental. | Quais contratos, fixtures e artefatos podem ser compartilhados entre hospedeiros e quais adaptações pertencem a um backend? |
| apklayer | Combina JVM e framework AOSP com bibliotecas e serviços nativos Linux, incluindo partes da pilha gráfica. | Qual recorte híbrido preserva o comportamento dos apps quando as interfaces do Linux precisam ser fornecidas pelo Aether no Mac? |
| Wine, Darling e Starnix | Separam execução, interfaces do convidado e serviços. Starnix compara a semântica de UAPI à do Linux. | Que fronteiras precisam de processos ou estado compartilhado e quais cabem em componentes locais testáveis? |

A comparação por projeto, os limites de licenciamento e a evidência para cada abordagem ficam na [pesquisa do ecossistema](../research/ecosystem/README.md). A escolha entre ART em ELF, ART portado ou conversão de DEX depende de comparar o mesmo contrato e os mesmos resultados. [Recomendações arquiteturais](../research/ecosystem/recomendacoes.md) · [ADR do ART](../decisions/decisoes.md#adr-005--hospedar-o-art-android-original)

## Sequência de investimento

1. **Compatibilidade e evidência pelo terminal.** Executar o ELF mínimo, estruturar o primeiro diagnóstico e comparar a saída da mesma fixture no ambiente de referência. Crescer para ABI, Bionic, DEX, JNI e serviços à medida que os casos exigirem.
2. **Isolamento e integração nativa.** Testar desde o primeiro runner a limpeza após falhas. Validar limites de acesso do hospedeiro antes de admitir APKs de terceiros. Abrir pela CLI a primeira janela de uma Activity controlada.
3. **Desenvolvimento e eficiência.** Provar reset, logs e execução repetível. Investigar ADB e depuração em etapas. Medir custos de startup e memória antes de acrescentar ativação preguiçosa, compartilhamento ou desligamento por ociosidade.
4. **Expansão.** Validar clientes externos quando houver um consumidor concreto, ampliar o portfólio de apps e preparar o backend Windows. Launcher Flutter, loja e catálogo de distribuição seguem fora dos marcos iniciais.

A visão futura inclui contratos, perfis e evidências de compatibilidade, suítes diferenciais, de segurança e regressão e benchmarks de execução, memória, gráficos e startup. Criar diretórios, stores ou serviços quando houver artefatos ou consumidores para eles. [Roadmap](../roadmap/roadmap.md)
