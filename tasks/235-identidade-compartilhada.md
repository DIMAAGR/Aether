# AET-235 — `sharedUserId` e rotação de assinatura genéricos

**Marco:** M07.5 · **Estado:** Planejada · **Depende de:** AET-073, AET-187, [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps)

**Objetivo.** Aceitar grupo de UID e rotação de certificado com as regras do Android 15 r1, para qualquer app.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Hoje.** `catalog.rs` recusa `sharedUserId` e `install_profile` recusa linhagem. `signers_compatible` aceita na atualização um certificado antigo sem conferir `INSTALLED_DATA`.

## Trabalho

- Ler as capacidades de cada certificado da linhagem.
- Corrigir `signers_compatible` **antes** de aceitar rotação na instalação.
- Ignorar o grupo numa instalação nova quando `sharedUserMaxSdkVersion` for menor que a API do aparelho.
- Propor o isolamento do grupo: UID, dados, permissões e processos em comum, em decisão própria.

## Critérios

- [ ] Fixtures próprias com chaves de teste: rotação com e sem cada capacidade, volta a certificado antigo e linhagem adulterada.
- [ ] Grupo: mesmo certificado entra, certificado alheio é recusado, app instalado não troca de grupo.
- [ ] Mesmos casos no Android de referência, na suíte diferencial.
- [ ] Nenhuma regra cita nome de pacote.
- [ ] O Gmail original instala no laboratório.
- [ ] Exposição no Aether Settings avaliada: mostrar grupo e troca de certificado no detalhe do app.

## Risco e reversão

Grupo de UID une dados de apps diferentes e reduz isolamento. Reversão: recusar de novo, sem converter instalações existentes.
