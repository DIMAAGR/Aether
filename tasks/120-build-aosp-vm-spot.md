# AET-120 — Compilar a receita AOSP numa VM spot do Google Cloud

**Estado** — Condicional. Começa depois que o build atual dos três lotes APEX terminar no Colab e o mantenedor abrir um projeto GCP com faturamento e orçamento definidos. Nada desta tarefa cria recursos ou custos sem autorização explícita.

**Dependências** — A [receita APEX em lotes](../tests/fixtures/aosp-profile/colab/README.md#receita-apex-em-lotes) da [AET-030](030-inicializacao-sessao.md), com as exportações dos três lotes revisadas no Mac.

**Origem** — Decisão do mantenedor em 10 dez. 2026: usar VM spot para reduzir o tempo de compilação da receita AOSP.

## Motivação

No Colab, cada runtime novo extrai cerca de 110 GiB do Drive, refaz a análise do Soong e recompila a partir da cópia de 8 dez. 2026. O runtime tem poucos núcleos. O Ninja do AOSP não distribui passos entre máquinas, e várias sessões do Colab em paralelo repetiriam o trabalho comum às três raízes. Uma VM spot com muitos núcleos, partindo de um disco já pronto, ataca as duas causas: o tempo fixo de restauração e o paralelismo.

## Proposta

- **Máquina.** VM spot com 48 a 64 vCPUs e pelo menos 128 GiB de RAM, numa imagem Linux fixada. A interrupção do spot é absorvida pelos marcadores `lot-<apex>.done` da receita e pelo `out` em disco persistente.
- **Armazenamento.** O workspace (fontes e `out`) fica num snapshot de disco persistente ou num bucket GCS na mesma região, não no Drive. O Drive continua com as exportações pequenas que o Mac baixa.
- **Incremental.** Ao fim de cada build, o snapshot é atualizado. A rodada seguinte parte dele, e o Ninja refaz só o que mudou.
- **Ciclo.** A VM sobe, restaura, compila, exporta e se desliga. Um alerta de orçamento acompanha o projeto.
- **Receita.** `build.sh`, `inputs.py`, `export.py` e `workspace.py` passam a receber a raiz do workspace e o destino das exportações por parâmetro. Um wrapper `gcloud` substitui o notebook. A proveniência registra a imagem, o tipo de máquina e a zona.

## Restrições

- Nenhuma chave privada vai para a VM, o bucket ou o repositório. A VM só produz artefatos sem assinatura e o APEX com as chaves de teste públicas do r1. A revisão de bytes e as assinaturas continuam no Mac.
- Conta de serviço própria, com acesso só ao bucket e ao snapshot da receita. Nenhum dado pessoal nos metadados da VM.
- Nenhuma verificação é desligada para ganhar tempo: lint, metalava, validações do APEX e NOTICE continuam como no Colab.
- O resultado precisa ser o mesmo da receita do Colab: mesmo `resolved.xml`, mesmas regras de seleção e os mesmos SHA-256 nas exportações quando as entradas forem iguais.

## Critérios de conclusão

- [ ] Registrar o projeto, a região, o tipo de máquina, a imagem e o orçamento aprovados pelo mantenedor.
- [ ] Migrar o checkpoint do Drive para snapshot ou GCS, conferindo o índice e o SHA-256 das partes.
- [ ] Parametrizar a raiz do workspace na receita e manter o notebook do Colab funcionando. Passar `check_recipe.py` e a baseline do M00.
- [ ] Rodar o plano e o build na VM. Comparar as exportações com as do Colab e registrar tempo, núcleos, custo e interrupções.
- [ ] Medir uma rodada incremental a partir do snapshot atualizado.

[Receita do Colab](../tests/fixtures/aosp-profile/colab/README.md) · [Evidências da AET-030](evidencias/030-binder-system-server.tsv)
