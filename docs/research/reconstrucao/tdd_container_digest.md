# AET-247 · Digest do inventário

Onda 2 sobre cb439cd7. Em src/subsystems/environment/container.rs, validate (138) calcula e confronta o digest antes de inspecionar o APK base e cada split. O adaptador privado inspect (133) entrega ao leitor o digest desses mesmos bytes. O inventário precisa corresponder ao manifesto. A reutilização termina com o buffer. Não se guarda um resultado por caminho nem se dispensa a verificação de identidade.

R247-CVD1 conta uma passagem para a base e duas para base e split. Verifica recusas por hash, identidade e APK inválido. Digest e leitor sintéticos, corpo de validate extraído. Em N splits o trabalho é linear no total de bytes. Não há justificativa medida para reter vários APKs em memória simultaneamente ou alterar a ordem de erros. A contagem não demonstra frequência no Notes instalado. [Recibos e limites](concorrencia_abertura.md#pacotes).
