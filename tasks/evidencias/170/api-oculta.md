# API oculta no domínio de aplicação

21/12/2026 · AET-170 passo 6. Mac ARM64, macOS 27, Android de referência API 35 de 16 KiB (AVD sem janela). Mesmo DEX, `libart.so` e `dalvikvm64` (variante 0004) nos dois ambientes. Sem sessão Android completa e sem janela.

## Leitura do código (ART `android-15.0.0_r1`)

- `hidden_api.cc:577–654`. Com a política ligada, `blocked` e `max-target-o` só são negados se o target SDK estiver definido e for maior que o da lista. Sem target, um membro `blocked` continua acessível. `max-target-p` e `max-target-q` seguem a mudança de compatibilidade, não o target.
- Consequência: a política (`-Xhidden-api-policy:enabled`) e o `VMRuntime.setTargetSdkVersion` do primeiro recorte são necessários juntos.

## Fixture

[HiddenApiProbe.java](../../../tests/fixtures/hidden-api/HiddenApiProbe.java), carregado por `-cp`, no domínio de aplicação. DEX df1c10ce…, igual em dois builds. Lê por reflexão um membro do `core-libart` de cada lista. Os flags foram conferidos com `dexdump` no jar 43ccd4e2…, o mesmo das sessões.

| Lista | Membro |
| --- | --- |
| `unsupported` | `VMRuntime.getCurrentInstructionSet()` |
| `max-target-o` | `CloseGuard.isEnabled()` |
| `max-target-q` | `EmptyArray.BYTE` |
| `blocked` | `VMRuntime.getSdkVersion()` |

## Resultado

Lote `aet-170/20261221-031644-hidden-api` (fixado), pasta `run2`, evidência bruta `run-20261221-001844.MDRADMZ7`, saída 0.

| Caso | `unsupported` | `max-target-o` | `max-target-q` | `blocked` | Aether |
| --- | --- | --- | --- | --- | --- |
| `off` | permitido | permitido | permitido | permitido | igual |
| `policy` (sem target) | permitido | permitido | negado | permitido | igual |
| `target-26` | permitido | permitido | negado | negado | igual |
| `target-28` | permitido | negado | negado | negado | igual |
| `target-36` | permitido | negado | negado | negado | **divergência conhecida**, saída 3 |

O caso `off` usa as opções que o worker tinha antes do passo 6: um app de terceiros alcançava as quatro listas.

## Divergência do `target-36`

Não vem da API oculta. A partir do target 29, `OatFileManager::RunBackgroundVerification` (`oat_file_manager.cc:789–866`) verifica em segundo plano os DEX que ficam no diretório de dados do processo. Neste laboratório esse diretório é vazio, e o prefixo vazio casa com qualquer DEX. O ART cria então `oat/` ao lado do DEX. A referência aceita (`oat/arm64/m03-hidden-api.vdex`). O perfil do laboratório não admite essa escrita e para antes do `main`. A primeira execução reprovou por isso (`run-20261221-001644.UdfsA8Tk`, saída 1, pasta `run`). A escrita não foi liberada. O caso fica na suíte com a parada declarada.

Em um app real, esse caminho só vale para DEX secundário carregado do próprio diretório de dados. Não foi exercitado em sessão. A conferir quando houver um consumidor.

## Sessões arquivadas com a especialização ativa

Releitura de 21/12 dos lotes ainda retidos. Em 14 sessões, 11 da calculadora (target 36) e três do Counter (target 35), o worker registrou o target e `disabled=[166236554]`. Nenhuma tem linha `hidden_api.cc … Accessing hidden`: os dois apps não tocaram em membro negado. Isso mostra que a política não causou regressão visível neles, e não que a negação ocorre na sessão. Só uma delas não tem linha fatal pelo ADR 084 (`20261221-022731-1429cf12cc/priority-after`, calculadora em QuickCore).

## O que falta

- O `target-36` do app real na sessão, que hoje só tem a linha `visual: art target=36`, e a lista de mudanças desabilitadas entregue por `setDisabledCompatChanges`.
- O controle de um app de sistema (`android:ui`), que continua sem a política.
- Os roteiros da calculadora e o Counter, com a tela livre e desbloqueada.

Reprodução, com a referência ativa (`tests/differential/reference.sh start`):

```sh
python3 -B tests/differential/managed-probes.py hidden-api --logs target/differential/suites/aet-170/<UTC>-hidden-api/run
```
