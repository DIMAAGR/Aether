# AET-120 — Compilar a receita AOSP numa VM spot do Google Cloud

**Estado** — Condicional. Começa depois que o build atual dos três lotes APEX terminar no Colab e o mantenedor abrir um projeto GCP com faturamento e orçamento definidos. Nada desta tarefa cria recursos ou custos sem autorização explícita.

**Dependências** — A [receita APEX em lotes](../tests/fixtures/aosp-profile/colab/README.md#receita-apex-em-lotes) da [AET-030](030-inicializacao-sessao.md), com as exportações dos três lotes revisadas no Mac.

**Origem** — Decisão do mantenedor em 10 dez. 2026: usar VM spot para reduzir o tempo de compilação da receita AOSP.

## Motivação

No Colab, cada runtime novo extrai cerca de 110 GiB do Drive, refaz a análise do Soong e recompila a partir da cópia de 8 dez. 2026. O runtime tem poucos núcleos. O Ninja do AOSP não distribui passos entre máquinas, e várias sessões do Colab em paralelo repetiriam o trabalho comum às três raízes. Uma VM spot com muitos núcleos, partindo de um disco já pronto, ataca as duas causas: o tempo fixo de restauração e o paralelismo.

## Proposta

- **Máquina.** VM spot com 48 a 64 vCPUs e pelo menos 128 GiB de RAM, numa imagem Linux fixada. A interrupção do spot é absorvida pelos marcadores `lot-<apex>.done` da receita e pelo `out` em disco persistente.
- **Armazenamento.** Três opções, decididas por medição:
  - Drive, onde o checkpoint já está e cujo espaço o mantenedor já paga pelo Google One. Esse espaço não vale para o Google Cloud, e por isso só o Drive evita custo novo de armazenamento. A VM usa o `rclone` para baixar as partes em paralelo e depende das cotas da API, com cerca de 750 GB por dia de upload. Um `tar --listed-incremental` pode limitar cada upload às mudanças do `out`.
  - Snapshot de disco persistente. Restaura em minutos, sem extração. Cobra por GB armazenado por mês, e os snapshots seguintes guardam só as mudanças.
  - Bucket GCS Standard na mesma região. Leitura rápida e sem custo de tráfego dentro da região. Também cobra por GB por mês.

  O Drive continua com as exportações pequenas que o Mac baixa. O disco persistente é apagado depois do snapshot, para não cobrar enquanto a VM está desligada.
- **Incremental.** Ao fim de cada build, o checkpoint escolhido é atualizado. A rodada seguinte parte dele, e o Ninja refaz só o que mudou.
- **Ciclo.** A VM sobe, restaura, compila, exporta e se desliga. Um alerta de orçamento acompanha o projeto.
- **Receita.** `build.sh`, `inputs.py`, `export.py` e `workspace.py` passam a receber a raiz do workspace e o destino das exportações por parâmetro. Um wrapper `gcloud` substitui o notebook. A proveniência registra a imagem, o tipo de máquina e a zona.

## Restrições

- Nenhuma chave privada vai para a VM, o bucket ou o repositório. A VM só produz artefatos sem assinatura e o APEX com as chaves de teste públicas do r1. A revisão de bytes e as assinaturas continuam no Mac.
- Conta de serviço própria, com acesso só ao bucket e ao snapshot da receita. Nenhum dado pessoal nos metadados da VM.
- O token do Drive usa o escopo `drive.file`, que só enxerga os arquivos criados pelo próprio `rclone`, ou pertence a uma conta separada com acesso só à pasta da receita. Ele entra na VM só durante a execução, é apagado no fim e nunca vai para o repositório nem para a imagem.
- Nenhuma verificação é desligada para ganhar tempo: lint, metalava, validações do APEX e NOTICE continuam como no Colab.
- O resultado precisa ser o mesmo da receita do Colab: mesmo `resolved.xml`, mesmas regras de seleção e os mesmos SHA-256 nas exportações quando as entradas forem iguais.

## Critérios de conclusão

- [ ] Registrar o projeto, a região, o tipo de máquina, a imagem e o orçamento aprovados pelo mantenedor.
- [ ] Medir a restauração a partir do Drive na VM. Comparar esse tempo, ao preço da hora da VM, com o custo mensal de snapshot ou GCS. Só migrar o checkpoint se a conta favorecer a migração, conferindo o índice e o SHA-256 das partes.
- [ ] Parametrizar a raiz do workspace na receita e manter o notebook do Colab funcionando. Passar `check_recipe.py` e a baseline do M00.
- [ ] Rodar o plano e o build na VM. Comparar as exportações com as do Colab e registrar tempo, núcleos, custo e interrupções.
- [ ] Medir uma rodada incremental a partir do checkpoint atualizado.

[Receita do Colab](../tests/fixtures/aosp-profile/colab/README.md) · [Evidências da AET-030](evidencias/030-binder-system-server.tsv)
