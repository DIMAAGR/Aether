# AET-241 · fronteira de arquivos e cópias Binder

Plano antes de editar produção, f2c73323. [Revisão nominal](revisao_file_entry.md). Quatro pilotos privados tests.reconstrucao.file_entry.FileEntry usando rustc em série, sem convidado, Binder real ou permissões modificadas.

- R241-FE1 test_path_pages. Eliminar Vec em with_path reusando o bloco de 4096 já existente. Não manter duas cópias do bloco. Conferir leituras e autorização por página, ausência de leitura depois do NUL, NUL no primeiro e último byte de página e de PATH_MAX, falta de terminador, overflow, falhas de acesso/cópia, bytes não UTF-8, barras consecutivas inclusive cruzando página, tratamento relativo, callback sem locks e erro do diretório. Comparar com dedup_by em dados sintéticos e exigir zero alocações novas para o caminho absoluto.
- R241-FE2 test_access_route. Uma guarda FILES depois da cópia e uma resolução de alias e de dispositivo no máximo. Conferir ordem e prioridade de Binder, volume, modo de sistema e privado, null, entropia, procfs, existência, máscara inválida e ausência. Nenhuma nova guarda antes de with_path ou através de I/O externo.
- R241-FE3 test_label_buffer. Evitar Vec temporário em creation_label::write usando a fatia validada de até 256 bytes. Preservar proprietário, contagem, recusa, exceções de memória, NUL, reset, sondagem de CREATE e política anterior em falha. Testar ordem das consultas sem autoridade externa. Alocação de String válida continua necessária no TLS.
- R241-FE4 test_binder_empty. read_bytes já retorna true para vazio sem consulta de acesso ou cópia. Antecipar exclusivamente esse resultado antes de SPACE. Medir zero locks em vazio. Para conteúdo, testar endereço, verificação, cópia, falha e Pending integralmente, sem retirar nenhum lock de dados. Não mudar publicação, validação depois da espera ou referências.

Não inferir redução temporal de uma contagem. Reverter por método em caso de divergência de erro, ordem de autorização, detentor da guarda ou efeito de estado. As provas simulam fronteiras, sem avaliar latência de IPC, sistema de arquivos ou execução Android.

## Execução

Ambiente local macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1, edição 2024. Cada seleção compila num temporário próprio com selecao.pilot. Original completo registrado por evidence-run. Substituir NOME em uma execução por vez.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.file_entry.FileEntry.test_NOME
```

IDs com prefixo `run-20261229-`. Red e controles de base saíram com 1 na asserção de custo, depois dos controles funcionais. Green e Refactor saíram com 0 e um teste cada.

| Caso | NOME | Red inicial | Red após inicializar mutex | Green | Refactor |
|---|---|---|---|---|---|
| FE1 | path_pages | 014638.ttchmdFA | 014719.mCO8G4Gg | 014712.HZtpfWEk | 014732.OpAaBDUs |
| FE2 | access_route | 014640.rwDuIQHI | — | 014704.sZGK6Cu8 | 014733.ayr7laQu |
| FE3 | label_buffer | 014641.p3hMzPX3 | 014719.JyCRNZrO | 014713.ytD3flgx | 014733.mHE6MJz6 |
| FE4 | binder_empty | 014641.PrxRtgev | — | 014706.X7cicBf1 | 014734.CkWM1nh9 |

Os primeiros pilotos misturaram a inicialização das travas do dublê com o custo do método. FE1 devolveu 8 e depois 2 alocações (014704.nvGvVjYM, saída 1). FE3 devolveu 17 e depois 5 (014705.ozw761Ga, saída 1). Inicializei os mutexes SPACE e, para FE1, FILES antes de zerar o contador. Mantive as asserções. Conferi a sensibilidade com o piloto corrigido lendo as versões da base no lugar da árvore ativa, sem reverter arquivos. Para essa conferência, trocar `python3 -B -m unittest` pelo comando abaixo antes do nome qualificado.

```sh
python3 -B -c 'import subprocess,unittest
from tests.reconstrucao import file_entry
class Base:
 def __truediv__(self,name):
  self.name=name
  return self
 def read_text(self):
  return subprocess.check_output(["/usr/bin/git","show","f2c73323:src/subsystems/linux/"+self.name],text=True)
file_entry.LINUX=Base()
unittest.main(module=None)'
```

- FE1. Oito sequências válidas sem resolução de diretório, seis delas não vazias. 6 → 0 alocações novas após inicialização. O dublê de directory_child continua criando o próprio caminho e foi conferido separadamente. Refactor evita reescrever o prefixo sem barras duplicadas. O conteúdo do bloco pode permanecer vivo durante o callback, com 4096 bytes por nível e dois níveis explícitos em renomeação e atributos. Não se mediu a pilha real ou o efeito de inlining. A ponte e a pilha do convidado não foram alteradas.
- FE2. Para 13 consultas, 24 → 13 aquisições de FILES, 18 → 10 resoluções por caminho, 10 → 6 classificações de dispositivo. Modo inválido e Pending de volume conferidos fora desse denominador. A seção crítica após o teste Binder já envolvia data_lookup e volume_access. Retirou-se apenas a soltura e retomada contíguas. Nenhum outro acesso a memória convidada ou I/O passou a executar protegido por FILES.
- FE3. Quinze cenários, 16 → 4 alocações novas. Três rótulos aceitos e um cujo alvo falhou na consulta ainda exigem o texto decodificado. Os dublês de permits não incluem a montagem e transporte de consultas da política real.
- FE4. Vazio passou de uma para zero aquisições de SPACE. Os quatro casos não vazios mantiveram exatamente uma aquisição, uma validação e a cópia somente se autorizada.
- Diff conferido via Context Mode, testes preexistentes idênticos à base. RTK via daily nos resumos Git, Context Mode nas consultas e no processamento de fontes e evidências. Nenhum Cargo, integração, baseline ou benchmark neste recorte.
