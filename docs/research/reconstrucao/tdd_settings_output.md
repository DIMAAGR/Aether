# AET-245 e AET-249 · Diagnósticos do provedor Settings

Plano em 74d13878. O contrato de [minimização de dados nos logs](https://developer.android.com/privacy-and-security/risks/log-info-disclosure) restringe a saída do hospedeiro. O [SettingsProvider](https://android.googlesource.com/platform/frameworks/base/+/ccbf84f/packages/SettingsProvider/src/com/android/providers/settings/SettingsProvider.java) exemplifica a distinção entre operação de escrita e recusa por permissão. Essa revisão histórica não é o oráculo de paridade do convidado. Não modificar as permissões, o formato ou a mensagem devolvida ao autor da chamada.

Em src/subsystems/android/settings/request.rs, Service::answer confere reply_flags antes de decodificar. call valida DESCRIPTOR, atribuição e extras. O método e o nome lidos nas linhas 89 e 90 são dados do parcel. A configuração LIST_config só usa prefixos autorizados em config_request. O caminho de retenção em kept_reply precede o teste de escrita. Para PUT_global e PUT_secure recusados, counter-audit imprime a chave na linha 150 e answer registra a mesma recusa de novo como exceção. Para método arbitrário, Table::of devolve None e unanswered inclui texto livre, também usado na resposta de banco e impresso por answer. enforce_readable e value_reply produzem motivos que igualmente pertencem à resposta. generation.rs em track_with também imprime o texto livre do erro de criação. Uma lista de campos permitidos no destino impede que novos motivos sejam copiados ao log.

Plano de controle usando leitor, escritor, provedor, tabela e código de resposta reais no piloto de Settings, região e serviço externos simulados. Em SO1 injetar método desconhecido com quebra de linha, verificar bytes integrais da resposta de banco e uma única linha sem o método. Em SO2 negar ambas as escritas com counter-audit, conferir mensagens exatas e uma linha por recusa sem nomes. Em SO3 induzir falha de aquisição com erro sintético, conferir ausência de mapeamento e nova tentativa funcional, sem mensagem livre. Falha de status e sucesso devem permanecer distinguíveis. Reversão conjunta das emissões e dos adaptadores. Não há opção do Settings administrativo a duplicar.
## Execução em 29/12

macOS 27 ARM64, rustc 1.100.1, Python 3.11.6. Prefixo run-20261229-. Rodar `python3 -B -m unittest` com o método exato de tests.reconstrucao.settings_output.SettingsOutput. O piloto compila o recorte com rustc em diretório privado e encaminha a saída capturada para preservar o diagnóstico. Cada Red terminou por presença da sentinela sintética na saída depois de validar as asserções do convidado.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| SO1 | test_unknown | 054620.9wjxuuBU | 054749.wPMF0WRp | 054946.aSPaR697 |
| SO2 | test_write | 054626.3GyNbVq8 | 054754.Velfie5k | 054950.OAJndZhw |
| SO3 | test_generation | 054632.GRTAXsE3 | 054754.ZbiR1bmB | 054951.aSTudBTO |

Para método desconhecido, somente status de banco, operação e UID. Para uma tentativa de escrita sem permissão, uma linha em lugar de duas sob counter-audit. Os códigos 3 e −1 e o texto completo permanecem na resposta de cada caso. A aquisição de região falhou com ErrorKind::Other e a nova tentativa obteve a posição zero. O diagnóstico de LIST_config continua limitado ao conjunto de prefixos estáticos aceitos pelo parser. Nenhuma nova formatação na leitura comum.

Na primeira verificação do adaptador, STB1 falhou em 054755.0bX5I90N por interpolação do argumento opcional fora do escopo da montagem nova. STB2–5 passaram. Restringida a interpolação à montagem com despacho e ajustada a visibilidade dos dois métodos que passam ao mesmo escopo de seus tipos na simulação. Os cinco controles STB passaram em 054952.MOyzYY0I, 054952.e0sUz3M6, 054953.qx5pzMeA, 054953.LTnjuWjc e 054954.zNm73hmV. Não há prova sobre outros provedores ou tempo de inicialização.
