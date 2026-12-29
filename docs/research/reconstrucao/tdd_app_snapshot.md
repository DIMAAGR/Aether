# AET-247 · Pais emprestados durante a projeção

Plano anterior ao Red sobre 96be9ceb. [Revisão dos chamadores](revisao_app_snapshot.md). Alvo exclusivo da implementação em app_snapshot.rs, entre JNI e project. Preservar funções públicas do módulo e manter project como consumidor inalterado. Não alterar prefixos de Projection::freeze, legados ou package_cache.

A descida deve manter um filho aberto por nível atual e emprestar root até o primeiro filho. Só relative necessita devolver um pai próprio quando a folha está na raiz. source pode abrir a folha com pai emprestado e nome fatiado, sem copiar o texto. A ordem das operações de criação, abertura e validação permanece a mesma. Não remover a resolução da cópia pelo nome, nem reutilizar estado entre chamadas. A falta de descritores pode deixar de causar falha em uma duplicação eliminada. Reverter o recorte se os consumidores deixarem de obter FDs independentes ou perderem uma verificação por nome.

Controles privados e sequenciais em tests.reconstrucao.app_snapshot.AppSnapshot, usando rustc pelo auxiliar selecao.pilot. Cada piloto extrai os métodos reais e usa a base instrumental de package_cache com criação em diretório temporário privado. Sem instalações existentes, sem symlinks para fora da fixture. Contadores medem invocações sobre o descritor instrumentado. Os dublês de cópia e verificação permitem provocar a troca em ponto determinado sem simular integralmente APFS, fclonefileat ou SHA-256.

* R247-AS1 · test_nested_parent. Primeiro nível já existente, segundo ausente. Exigir duas tentativas de mkdir e duas aberturas, zero duplicações, pai próprio e nome correto. Recusar ausência sem criar, caminho relativo, componente vazio, ancestral e link. Preservar a raiz do chamador.
* R247-AS2 · test_root_leaf. Exigir uma duplicação se o pai devolvido for a própria raiz, FD distinto e utilizável após fechar o original. Para source de folha direta exigir zero, nem diretório nem link podem passar como arquivo regular.
* R247-AS3 · test_named_copy. Trocar a pasta de destino depois da cópia e antes da verificação. Exigir falha pelo conteúdo visível, reabrir os níveis esperados e confirmar o conteúdo originalmente clonado. No caminho normal exigir verificação e três descidas sem duplicação. O controle trata a troca antes da reabertura, sem garantia de estabilidade posterior.

Os casos só serão executados na janela acordada. O mesmo recorte de código e os mesmos controles devem atravessar Red, Green e Refactor.

## Execução em 28/12/2026

Janela exclusiva sobre da17dcaa. macOS 27 arm64, rustc 1.100.1, Python 3.11.6. Um seletor por processo, por fase. Comando de AS1, variando apenas o último método.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.app_snapshot.AppSnapshot.test_nested_parent'
```

IDs locais com prefixo `run-20261228-`. Cada Red terminou em 1 com divergência do número de duplicações. Cada Green e Refactor terminou em 0 com um teste.

| Caso | Red, observado e esperado | Green | Refactor |
| --- | --- | --- | --- |
| AS1 test_nested_parent | 225013.YIaRuEsp · 1, esperado 0 | 225028.cgEnz0Tq | 225045.rQCB2fUl |
| AS2 test_root_leaf | 225015.UVyBJx1o · 1, esperado 0 em source | 225030.uGUHa2o3 | 225047.FqGJh3ie |
| AS3 test_named_copy | 225016.6OMEijLR · 3, esperado 0 | 225032.QK2ElSPB | 225048.Veq2K6TM |

No Green a descida passou a representar a raiz emprestada pela ausência de filho aberto. No Refactor, descend:21 usa uma fatia por componente, relative:46 documenta a retenção do pai e source:55 abre com o pai emprestado. AS2 continua exigindo um clone para a folha de relative e AS3 continua exigindo três aberturas de pasta em cada operação. A cópia substituída foi rejeitada antes da verificação positiva. A montagem remove a visibilidade pub(super) por extrair as funções em uma crate sem pai.

Estado e revisão por RTK, consulta da fonte via Context Mode, processamento das evidências e comparação do arquivo original em ctx_execute. A partir de project:65 até o fim, o arquivo permaneceu idêntico à base, inclusive os testes congelados. A prova focal mede duplicações e preservação de chamadas, sem build do produto, boot, regressão ou medição de tempo de abertura.
