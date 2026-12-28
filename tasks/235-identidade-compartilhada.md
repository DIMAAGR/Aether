# AET-235 — `sharedUserId` e rotação de assinatura genéricos

**Marco:** M07.5 · **Estado:** Em andamento · **Depende de:** AET-073, AET-187, [ADR 115](../docs/decisions/decisoes.md#adr-115--importação-de-distribuições-gapps)

**Objetivo.** Aceitar grupo de UID e rotação de certificado com as regras do Android 15 r1, para qualquer app.

**Origem.** [Levantamento de distribuições GApps](../docs/research/distribuicoes-gapps.md#11-o-que-nos-trava-hoje). [Evidências](evidencias/231/README.md).

**Situação em 27/12/2026.** Rotação pronta e em uso pelo Gmail original. `sharedUserId` não começou. [Evidência](evidencias/235/README.md).

**Antes.** `catalog.rs` recusa `sharedUserId` e `install_profile` recusa linhagem. `signers_compatible` aceita na atualização um certificado antigo sem conferir `INSTALLED_DATA`.

**Alvo real, MindTheGapps para Android 15.** Três componentes conferidos no laboratório em 27/12/2026. Os três só têm assinatura v3.

| Pacote | Versão | minSdk | `sharedUserId` | Certificados na linhagem |
| --- | --- | ---: | --- | ---: |
| `com.google.android.gms` | 24.28.35 (242835044) | 35 | `com.google.uid.shared` | 3 |
| `com.google.android.gsf` | 15 (35) | não anotado | `com.google.uid.shared` | 2 |
| `com.android.vending` | 41.9.17-31 (84191730) | 31 | nenhum | 2 |

O certificado atual do Play Services (`5f239127…`) não é o do Services Framework (`7ce83c1b…`), e os dois pedem o mesmo grupo. A entrada no grupo depende então da linhagem. O certificado mais antigo do Play Services não tem a capacidade de UID compartilhado. O Services Framework declara `hasCode` por recurso, que a leitura do manifesto precisa resolver.

## Trabalho

- [x] Ler as capacidades de cada certificado da linhagem.
- [x] Corrigir `signers_compatible` **antes** de aceitar rotação na instalação.
- [ ] Ignorar o grupo numa instalação nova quando `sharedUserMaxSdkVersion` for menor que a API do aparelho.
- [ ] Propor o isolamento do grupo: UID, dados, permissões e processos em comum, em decisão própria.

## Critérios

- [ ] Fixtures próprias com chaves de teste: rotação com e sem cada capacidade, volta a certificado antigo e linhagem adulterada.
- [ ] Grupo: mesmo certificado entra, certificado alheio é recusado, app instalado não troca de grupo.
- [ ] Mesmos casos no Android de referência, na suíte diferencial.
- [x] Nenhuma regra cita nome de pacote.
- [x] O Gmail original instala no laboratório.
- [ ] Exposição no Aether Settings avaliada: mostrar grupo e troca de certificado no detalhe do app.

## Risco e reversão

Grupo de UID une dados de apps diferentes e reduz isolamento. Reversão: recusar de novo, sem converter instalações existentes.
