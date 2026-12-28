# AET-235 — Evidência: rotação de assinatura e o Gmail original

27/12/2026. macOS 27.0, Mac M3 de 8 GB, `counter-audit` sobre 0.23.53. Sem build para usuários. Conta de teste no laboratório, só para abrir e olhar.

## Insumo

Gmail 63090659, original e íntegro. Assinado em v3.1, com dois certificados: `7ce83c1b…` atual e `f0fd6c5b…` antigo. O antigo mantém dados instalados, UID compartilhado, permissão e autenticação, e **não** permite voltar a ele.

## O que mudou

| Regra do Android 15 r1 | Antes | Agora |
| --- | --- | --- |
| Capacidade de cada certificado antigo | Ignorada | Lida e conferida em cada uso |
| Atualizar com certificado antigo | Aceito **sem** conferir a capacidade | Só com dados instalados ou volta permitidos |
| Bloco v3.1 | Recusado | Usado no aparelho com a API que ele pede |
| `uses-native-library` | Recusado | Opcional não impede. Obrigatória ausente recusa quando o target passa de 30 |
| Atributo de `activity-alias` que o Android não lê | Recusava o app | Ignorado, o alvo decide |
| Mudar componente próprio sem `DONT_KILL_APP` | Recusado, o app caía | Estado gravado e app encerrado, também antes do primeiro quadro |
| Consulta com `GET_RESOLVED_FILTER` | Recusada | Devolve filtro, prioridade, rótulo e ícone, em ordem de prioridade |
| Documento sem `NEW_TASK` | Recusado, o app caía | Volta à tarefa que já existe e recebe o pedido. Outro documento segue recusado |

A segunda linha era falha de segurança: um certificado abandonado podia atualizar um app sem ter esse direito.

## Resultado

- Suíte: 1397 aprovados, 0 falhas, 22 ignorados (`run-20261227-213127.a4tpweks`).
- Primeira abertura: o Gmail liga os serviços do Exchange, pede para ser encerrado e a sessão termina com aviso. A leitura do r1 indica que o Android remove uma tela sem estado salvo. **Não foi comparado com o Android de referência.**
- Segunda abertura: apresentação e tela de contas, com a conta de teste reconhecida (`activity-09ac373bc0ea5cefaada42abb477d9eb`).
- Caixa de entrada aberta com a conta (`activity-ef4d7b2eb2a898e389d1d49e3b16acfc`), encerramento limpo.

## Primeira vez, do começo ao fim

Reinstalado do zero no laboratório. Apresentação, tela de contas e caixa de entrada numa só sessão, com encerramento limpo: `activity-506013b79a18384f13f25cbe39cc709f`. Uma execução.

Antes, o app caía entre a tela de contas e a caixa. Havia duas causas, as duas de janela, tratadas na [AET-199](../../199-menu-em-tela-cheia.md#janela-escondida-pelo-app-27122026).

## Não verificado

- Volta a certificado antigo, linhagem adulterada e certificado sem cada capacidade em instalação real. Só há testes sintéticos.
- Comparação com o Android de referência.
- Ler ou enviar mensagens, notificações e sincronização em segundo plano.
- `android:order` em `activity`. Em serviços e receptores ele já vale.
- `documentLaunchMode` do manifesto não abre outra tarefa. A tela entra na tarefa atual.
