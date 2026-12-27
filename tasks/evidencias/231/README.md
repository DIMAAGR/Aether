# Evidências da AET-231 · 27/12/2026

Laboratório, `aether-counter-audit` da `0.23.53+211`, M3 com 8 GB. Nenhum e-mail ou token foi guardado: os registros que os tinham foram apagados depois de extrair os horários.

## Originais do Google

Baixados com autorização do mantenedor. Ficam em `essentials/google-apps-originais/`, fora do Git.

| App | SHA-256 confere | `apksigner` | Signatário | Aether, exame estático | Aberto no laboratório |
| --- | --- | --- | --- | --- | --- |
| Play Store 82921510 | Sim | v2 e v3 | `f0fd6c5b…` | Compatível | Instala, inicia o processo e para no provedor `gservices`. Nenhuma tela |
| Drive 212668145 | Sim | v2 e v3 | `f0fd6c5b…` | Compatível | Instala, mas a preparação recusa as bibliotecas de 4 KiB que o app não deixa extrair |
| Gmail 63090659 | Sim | v2, v3 e v3.1 | `7ce83c1b…`, com rotação de `f0fd6c5b…` | Compatível | Não instalado. A rotação deve ser recusada |

O exame estático disse “compatível” para o Drive e a preparação recusou depois. O exame precisa dizer o mesmo que a preparação.

## Play Store e `gservices`

Uma execução, encerrada com código 3 e sem tela. A Play Store pediu `com.google.android.gsf.gservices` sete vezes. A cada vez o microG abriu, ficou pronto e saiu, em cerca de 8 s, e ela recebeu `Failed to find provider info`.

Causa, lida no código: a sessão de fundo adota como principal o processo da tela inicial (`activity/authority.rs`, início de `serve_visual`). No microG essa tela declara `:ui`. Os provedores estão no processo sem sufixo, e `provide_now` só procura no principal. Vale para qualquer app com essa divisão.

## Espera do pedido de token

Do pedido até a recusa `UNREGISTERED_ON_API_CONSOLE`, com o microG fechado e a mesma build. Três execuções seguidas, sem amostrador, medidas com [etapas.py](etapas.py). Em segundos.

| Etapa | 1 | 2 | 3 | Mediana |
| --- | ---: | ---: | ---: | ---: |
| Sessão do microG nasce | 2,01 | 2,04 | 2,53 | 2,04 |
| `installd` fica pronto | 1,64 | 1,57 | 1,62 | 1,62 |
| Primeiro processo, até o ART | 2,43 | 2,20 | 2,62 | 2,43 |
| ART e app do primeiro processo | 0,97 | 0,96 | 1,00 | 0,97 |
| Segundo processo, até o ART | 2,28 | 2,32 | 2,41 | 2,32 |
| ART e app do segundo processo | 0,95 | 0,96 | 1,02 | 0,96 |
| microG recebe e prepara o pedido | 0,18 | 0,22 | 0,27 | 0,22 |
| Rede e volta ao app | 0,44 | 0,45 | 0,43 | 0,44 |
| **Total** | 10,91 | 10,72 | 11,91 | 10,91 |

O `etapas.py` separa a volta do Google da entrega ao app por uma linha que também aparece antes, então essas duas saem trocadas de sinal. A tabela usa a soma delas, que é correta.

Uma execução à parte, com `sample` nos processos, mostrou `package::inspect` dentro de `bind_installed_worker` no `installd` e nos dois processos do app. Cada um relê, recalcula o SHA-256 e reinspeciona o APK de 108 MB. O amostrador atrasa tudo, então esses tempos não contam. **Não separado:** quanto de cada etapa é essa reinspeção, e o que ocupa os 2,04 s da primeira.
