# AET-246 · E29 e E55 · Recursos da sessão e da apresentação

Abertura 90578167, edição sobre 65211e2d em 28/12/2026. macOS 27 arm64 e rustc 1.100.1. A geração corresponde ao binário compilado e à raiz do runtime do processo. Cada descritor estático liga o nome aos bytes do build. No bundle, janela e biblioteca têm caminhos separados inicializados uma única vez. Em desenvolvimento e para os dois executáveis de auditoria o caminho já é constante de build. Os arquivos continuam sujeitos a leitura e comparação por uso. Uma ausência deixa a causa de I/O intacta. Bytes divergentes produzem InvalidData. A próxima tentativa pode observar um reparo sem reiniciar o processo.

A sessão em `activity.rs` conserva a exigência de conferir bytes apenas em Preview no modo hospedado. Em `activity/presenter.rs` a via Rust abre o próprio executável. A via externa confere o binário selecionado, e só pedidos de páginas conferem a biblioteca Web. Os dois mantêm seus filtros de autoridade e passam decisões já autorizadas a `session/assets.rs`. A ordem é Counter, Script e janela comum. Os artefatos de auditoria são compilados apenas com counter-audit e não substituem os recursos instalados por fallback. CLI e Settings não ganham opções nem privilégios.

## Piloto isolado

Para uma passagem, substituir NOME por um único método da tabela. A raiz instrumentada da fixture conta as resoluções. Só o diretório descartável contém os artefatos sintéticos. Nenhum deles é executado.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec '
umask 022
d=$(mktemp -d)
export OUT_DIR="$d/build"
trap "rm -rf \"$d\"" EXIT
mkdir "$OUT_DIR"
for file in aether-window aether-web.dylib counter-clicks app-script
do
    printf %s "$file" > "$OUT_DIR/$file"
done
rustc --edition 2024 --test tests/reconstrucao/recursos.rs -o "$d/pilot" --cfg "feature=\"bundled-runtime\"" --cfg "feature=\"counter-audit\""
"$d/pilot" --exact NOME --nocapture
'
```

Logs com prefixo `run-20261228-`. Red saiu com 101 e os demais com zero. O custo externo de cada passagem foi de 0,19 a 1,14 s incluindo compilação. Cada seleção executou um caso, reportado em 0,00 s por libtest.

| Método | Red | Green | Refactor |
|---|---|---|---|
| both_consumers_use_the_same_asset_keys | 164440.A5Blg11v | 164551.5YM4RUaC | 164612.NO3k4zz0 |
| audit_selection_does_not_resolve_window | 164507.NKt08NUn | 164552.aOHmixN7 | 164613.kT0jWVgA |
| paths_are_once_per_key_but_files_are_rechecked | Caracterização de preservação | 164553.EDIVJPqV | 164614.SNXX5gXf |

- O Red estrutural encontrou web_asset independente. O segundo Red compilou dentro do piloto os seletores originais de 65211e2d, linhas 365–372 e 450–488 de activity.rs, e a seleção da sessão nas linhas 549–557. O comando completo ficou em argv.nul. O caminho de Counter e o de Script estavam corretos, porém a sessão resolveu a janela comum uma vez quando o esperado era zero. Após a migração o mesmo controle chama diretamente o seletor do produto. A refatoração unificou o literal de nome de build e de instalação.
- A preservação foi controlada em quatro threads sincronizadas, duas por chave. Janela válida e biblioteca ausente são independentes. Criar a biblioteca recupera a leitura. Trocar o conteúdo da janela pela biblioteca é detectado e restaurar os bytes originais recupera o uso. Foram duas consultas à raiz no bundle e zero fora dele. A primeira execução desse controle já passou e não foi contada como Red.
- Repetições focais do terceiro método sem counter-audit em bundle e desenvolvimento deram 164619.bSF2M7TC e 164619.WW1wMx4B. Sem essa feature os dois arquivos opcionais também foram omitidos. Com counter-audit sem bundle, o terceiro e o segundo métodos deram 164619.tS5mI0hg e 164620.w7ZAF3kL.

O piloto não exerce o spawn, a assinatura do instalador ou uma corrida entre a comparação e a abertura pelo host. Não mede ganho de latência do aplicativo. Em regressão, reverter os dois consumidores com a fachada e os descritores, mantendo admissões e verificações de arquivo. A compilação do produto e o índice após edição ficam com a coordenação. RTK resumiu Git. Context Mode localizou os usos e processou as condições de seleção e build. As passagens foram preservadas por evidence-run sem RTK. Não se executou o legado.
