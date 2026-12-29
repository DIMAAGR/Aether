# AET-241 · Coleta de uma amostra de abertura

Plano anterior ao Red em 40648878. [Revisão](revisao_startup_regime.md). Somente startup.rs. Manter as duas fontes em seus regimes, a ordem dos erros e o contrato de Record e parse. Sem nova preferência.

* SR1 test_preview_pass. Instrumentar quantas vezes o parser requisita o iterador de preview, uma vez inclusive com animação longa. Preservar primeiro recibo, marcas únicas, fase de repouso, encerramento, PID, tempos e erro de interação, inclusive com linha de apresentação tardia ou inválida.
* SR2 test_private_inputs. Usar arquivos sintéticos em pasta privada e nomes fixos dos dois brokers. Recusar link em raiz ou folha, hardlink, diretório, FIFO sem escritor e UTF-8 inválido. Assegurar que O_NONBLOCK antecede a prova de arquivo regular com alarme de proteção. Aceitar os dois modos normais do preview. Não relatar o conteúdo. Verificar que frames fica vazio nas recusas.
* SR3 test_replaced_input. Após o parse e antes de publicar as marcas, substituir por outro inode do mesmo tamanho, crescer arquivo ou trocar a sessão. Exigir erro e nenhuma publicação. Não inferir que o material anterior à primeira abertura seja autenticado por esses controles.

Em tools/android_session/session.py:168,2857 o preview é criado com open wb sob umask. O direto usa presenter.rs:534 e binder_domain.rs:49–55, modo 0600. private_files::read_versioned_object exige 0600 e pré-aloca o tamanho integral. diagnostics::checked_stream não fixa o diretório nem contrasta o nome no fim. O Admin lê janelas de cauda para outra finalidade. Reusar package_cache::directory e private_files::open, same_version e same_directory. Ler até o tamanho observado e um byte extra para detectar crescimento, sem impor um teto arbitrário. A memória ainda depende do volume registrado. Se os modos válidos ou erros mudarem, reverter só o leitor e conservar os controles focais.

## Execução em 28/12/2026

macOS 27 arm64, Python 3.11.6, rustc 1.100.1. Uma execução privada por seletor, em série. Exemplo da primeira, variando somente o nome do método na matriz.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.startup_reader.StartupReader.test_preview_pass'
```

Prefixo local `run-20261228-`. Um teste em cada invocação. Os três Red tiveram código 1 por asserção causal. Cada Green e Refactor saiu com código 0.

| ID e seletor | Red e divergência | Green | Refactor |
| --- | --- | --- | --- |
| SR1 test_preview_pass | 225720.KL6gUd3i · duas passagens, esperada uma | 225748.TvI9ns2u | 225816.kCNdFrg3 |
| SR2 test_private_inputs | 225723.1sUK6ExC · link do preview aceito | 225750.GXlmcOb6 | 225818.wwvxjtlD |
| SR3 test_replaced_input | 225724.JZr7EXJD · marcas publicadas após substituir o broker | 225751.XyiwmiE9 | 225818.XXIepday |

O Green alterou apenas Record::collect e parse. SR1 usa um receptor com contador de lines sobre texto real, inclusive cinco mil apresentações extras. SR2 e SR3 extraem o parser, o método e as primitivas Rust de abertura e comparação. O piloto declara as constantes de Darwin e encaminha openat à libSystem. O ponto de injeção após a análise substitui, amplia ou troca a pasta antes da gravação no OnceLock. Em SR2 o alarme de três segundos protege contra um bloqueio no FIFO.

No Refactor, Record::collect:70 nomeia as duas versões, usa a constante do preview nas duas consultas e documenta os modos e a abertura não bloqueante. parse:153 retém referências para a primeira apresentação, três eventos e um excedente, descartando animações subsequentes sem reler o preview. A publicação ocorre após conferir versões pelo nome e a identidade da pasta. Essas consultas custam metadados adicionais. Não são uma transação atômica nem provam a origem de conteúdo substituído antes da abertura. Não há teto absoluto para arquivos já extensos. O comprimento inicial limita o crescimento de cada leitura e o byte extra detecta excesso. A prova mede passagens e efeitos, sem demonstrar ganho de tempo.

Estado por RTK, consultas por fonte e inspeção das nove evidências com Context Mode. A comparação do trecho cfg(test) com o original confirmou igualdade. Nenhum teste anterior, compilação integrada, app real ou medição de usuário foi executado.
