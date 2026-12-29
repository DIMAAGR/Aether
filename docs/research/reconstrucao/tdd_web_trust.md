# AET-249 · A confiança no WebView acompanha a versão conferida

29/12/2026, sobre be2f97b1. `Neighbors::web_provider` guardava em `web_trusted` o resultado da conferência do código e não o descartava quando `changed_packages` relatava outra versão de org.aether.webview. Uma versão nunca conferida podia ser oferecida na mesma sessão. A invalidação passa a ocorrer junto da retirada de `known` e das bibliotecas do pacote. Outro pacote não provoca nova leitura. Sem watch ativo não há aviso de mudança e a versão conhecida permanece, como antes.

R249-WTR1 test_changed_provider. Red 102232.OsCJk5ID, versão 2 oferecida sem conferência. Green 102240.O1wJ8yxe. Sete casos de neighbor_authority com saída zero, 102241.p5GypJKo a 102244.x3nqNAbM. Piloto com dublês de arquivo e estado, sem APK real. Reversão, remover a linha.
