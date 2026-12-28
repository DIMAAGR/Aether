# AET-244 · Produtor e perfil hierárquico

[Contrato](../../../src/core/contracts/telemetry.rs) e [provas focais](../../../src/core/services/telemetry/mod.rs) da [AET-244](../../../tasks/244-perfil-hierarquico.md). Base de entrada `f6abb593` com alterações locais preservadas. macOS 27.0 26A428 arm64, SDK 27.0, Rust 1.100.1 20ddd0171, Cargo 1.100.1 3acc79c0c, Python 3.11.6. A fixture fica no módulo reconstrucao_profile com relógio local por thread e metadados sintéticos. Sem app, Android, credenciais, benchmark ou sessão gráfica.

## Contraprovas definidas antes da implementação

- P244-01. O produtor desligado preserva o valor da closure e não lê relógio. O ativo deve registrar a marca com uma leitura, transmitir métricas opcionais sem transformar zero em ausência e recusar capacidades inválidas.
- P244-02. Um retorno por erro com `?` fecha filho e pai, preserva erro e volume. Um pânico controlado desenrola sem deixar pai na marca seguinte. O teste captura o pânico somente na fronteira da fixture.
- P244-03. Pai de 100 unidades com filhos 40–80, 20–60 e 90–100 tem 30 próprias. Neto, outra thread e outro trace não descontam de novo. Recusar filho fora do pai e perda de cobertura.
- P244-04. Produtor termina sem dreno concorrente. Capacidade um conserva a primeira de três marcas e acusa duas perdas. Exportador desconectado não interfere na função e produz contador específico.
- P244-05. Exportar JSON com limite exato, recusar um byte a menos sem prefixo, distinguir CPU ausente de zero e rejeitar nome fora do catálogo permitido.

Controle inicial usa o caminho desligado que apenas delega a operação, mede o intervalo bruto na agregação e indica exportação indisponível. O Red exige o desvio de comportamento correspondente em cada teste.

## Resultados por passagem

Em 28/12/2026, cada ID passou individualmente pelo filtro exato. O diretório de cada log é `~/.local/share/aether-context-tools/logs/run-20261228-` seguido do sufixo da tabela. stdout.log, stderr.log e exit.txt permanecem originais. Cada Red executou um teste com status 101 pela causa indicada. Green e Refactor tiveram status zero, exatamente um aprovado e nenhum ignorado. Tempos de parede aproximados pelo registro UTC em segundos inteiros, incluindo inicialização, compilação e disputa de build quando houver. Não medem custo do produto.

| ID | Desvio observado no Red | Red | Green | Refactor |
|---|---|---|---|---|
| P244-01 | zero leituras com produtor solicitado, esperada uma | 162343.g7nY3BsA · 1 s | 162505.vxF3H0xH · Cargo, 92 s | 162851.sHFNM0vO · < 1 s |
| P244-02 | zero eventos após retorno e unwind, esperados quatro | 162346.tGzl0mai · < 1 s | 162652.0NdINgJI · Cargo, 16 s | 162855.5xZsKKEX · < 1 s |
| P244-03 | tempo bruto 100 em lugar do próprio 30 | 162349.gn4LJsUO · < 1 s | 162719.zFK7qMba · 1 s | 162857.NPF71To0 · < 1 s |
| P244-04 | zero eventos e perdas em lugar de um e duas | 162351.MGQEWmxf · < 1 s | 162722.tCMZ3xaQ · < 1 s | 162859.DHCcb3os · < 1 s |
| P244-05 | exportação indisponível dentro do orçamento | 162355.GoQcOKhL · < 1 s | 162724.o0O0jsqP · < 1 s | 162904.Oe5rfugQ · < 1 s |
| P244-06 | após exportar o filho em lote anterior o último lote inventava três unidades próprias para o pai | 162752.tWIeEuC4 · < 1 s | 162805.xMIkb986 · < 1 s | 162850.WgdOtvn3 · < 1 s |

O primeiro uso de P244-01 apenas com telemetry falhou na compilação, 162247.Me76vPXW, status 101 em 14 s, sem Red. Havia um literal inferido como i32 na prova com erro u32, corrigido antes da primeira execução, e sete referências indisponíveis no perfil do produto sem keystore em package_installer, manifest e zygote. O manifesto passou a selecionar keystore,telemetry no produto. A etapa isolada autorizada usou os próprios arquivos da árvore e o mesmo nome completo do teste. A mensagem de pânico `controlled` em P244-02 pertence ao controle explícito de unwind. Não é um caso de encerramento do processo, falha fatal Android ou aprovação por status isolado.

Compilações locais do harness com status zero, na ordem Red 01–05 (162338.IrEgenq3, 2 s), Green 03–05 (162716.eXgMX0jd, 1 s), Red 06 (162747.REyJvlQP, 2 s), Green 06 (162803.SFFv9d7b, 2 s) e Refactor (162840.xCkgoOza, 6 s). A última não emitiu avisos. A refatoração unificou os escopos tipados e passou a construir um índice de filhos uma vez por lote. O acesso ao cálculo nas provas acompanhou a mudança de receptor sem alterar resultados esperados. Cada grupo usou um único binário e cada chamada individual passou exatamente um nome.

## Reprodução focal

Para o produto, usar apenas um ID autorizado do [cadastro](../../../tests/reconstrucao/cases.tsv) por vez. Exemplo do comando de Green.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec python3 -B tools/architecture/focused.py "$1"' focused P244-01
```

Para reproduzir o isolamento na raiz da árvore, criar diretório privado como o usado em `target/p244.bdP5O8wo`. O redirecionamento de caminho no rustc, aplicado a partir do primeiro Green isolado, devolve a file!() os nomes relativos exigidos pelo exportador. A receita ilustra um caso individual. Para outro ID usar o campo name correspondente sem abreviar.

```sh
d=$(umask 077; mktemp -d target/p244.XXXXXXXX)
cat > "$d/harness.rs" <<EOF
mod core {
    pub(crate) mod contracts {
        #[path = "$PWD/src/core/contracts/telemetry.rs"]
        pub(crate) mod telemetry;
    }
    pub(crate) mod services {
        #[path = "$PWD/src/core/services/telemetry/mod.rs"]
        pub(crate) mod telemetry;
    }
}
EOF
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal rustc --remap-path-prefix="$PWD/"= --edition 2024 --test --cfg 'feature="telemetry"' "$d/harness.rs" -o "$d/harness"
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal "$d/harness" core::services::telemetry::reconstrucao_profile::exclusive_unions_local_children --exact --nocapture
```

## Contrato entregue e alcance

- `Session::channel` separa produtor de consumidor e limita a capacidade a 4 MiB de eventos, sem incluir a estrutura interna da fila. O dono autorizado injeta Context e relógio monotônico em ns. `Session::producer` recebe geração de thread e trace. Cada produtor tem pilha lógica local até 64 níveis, sem Send ou Sync. A sessão é emprestada enquanto em uso. `Producer::disabled` não faz alocação de coleta nem recebe relógio. A exclusão de módulos sem feature pertence às fachadas.
- `site!` aceita literal e fornece módulo, arquivo e linha. `timed` observa retorno genérico, `timed_result` distingue Ok e Err e o guard restaura o pai no unwind. `mark` e `emit` permitem marcos e métricas opcionais. Contadores específicos sinalizam saturação, desconexão, relógio inválido e profundidade. `try_send` não aguarda o exportador. Esta implementação usa canal limitado compartilhado da biblioteca padrão. Não demonstra ausência de contenção interna nem equivale ao anel por thread proposto.
- `Collector::drain` preserva as perdas acumuladas, estado terminal e fragmentação. O consumidor pode rodar em outra thread. Após fechar a sessão, um lote completo permite calcular o próprio por união dos filhos diretos locais. Um lote fragmentado, ativo ou com perda retorna ausência. A exportação JSON v2 em `Batch::write_json` aceita até 64 MiB e confere limite e alfabeto dos campos antes de enviar o lote ao destino. O dono precisa descartar o temporário após falha física. Workloads com vários lotes exigem remontagem antes do cálculo global.
- O código deste recorte não se auto-observa. Tipos, construção, leitura de contadores, registro, fechamento, união e escrita ficam explicitamente excluídos de emissão recursiva. Os casos usam apenas sites estáticos sintéticos. A bateria de custo, equivalência com stages v1, catálogo do produto, habilitação administrativa, controle de identidade, prazo, relógios entre processos e conexão ao runtime continuam fora dessas seis provas.

### Próxima integração sem duplicar medições

O serviço não deve importar os consumidores. Em `src/core/app`, passar o produtor ao fluxo síncrono e selecionar **um** destino em cada chamada. Sem captura nova preservar o legado. Durante coleta usar o guard uma vez e projetar v1 no consumidor quando necessário, antes de substituir o leitor. Não medir novamente uma operação já envolvida por stages. Ordem sugerida para integração, por arquivos sob esse diretório.

| Fluxo | Pontos atuais | Cuidado |
|---|---|---|
| Seleção de app | admission_check.rs 66, 98, 102, 104 e 145, activity/visual.rs 421, 832, 868 e 875 | distinguir os dois select.signature por site, preservar bytes e erro |
| Seleção e vínculo de artefato | activity/visual/container.rs 1273 e external.rs 95–112 | uma medição por leitura, hash, outline, certificado ou identidade, sem argumento privado |
| QuickCore | activity/regime.rs 226–393 | isolar geração e reuso, sem misturar consulta em memória com abertura de arquivo |
| Serviço e spawn | activity/direct_domain.rs 151–314, app_worker.rs 451, 512, 804 e 894, visual_request.rs 396 | medir as chamadas locais no pai e propagar apenas correlação autorizada ao filho. Um início do worker tem outro produtor |

Os controles históricos, CLI, Settings e launchers permanecem inalterados neste recorte. Reverter por retirada da feature e desconexão de adaptadores, mantendo a leitura dos logs originais. Nenhuma prova de benchmark, regressão integrada ou M00 foi iniciada.

### Integração focal após Refactor

Em `859660e8` com edições locais, P244-05 no produto via comando focal anterior trocando apenas o ID, features keystore,telemetry. Evidência `run-20261228-163050.YXVALneh`, status 0. Um teste aprovado, zero ignorados e 1.493 filtrados, sem assinatura fatal. Entre 19h30min50s e 19h31min17s UTC, 27 s de parede, Cargo 25,64 s e libtest 0,00 s na resolução exibida. Os 13 avisos de lib test ficaram fora do recorte. Dois imports em linux/mod.rs 34–35, argumento em presentation.rs 1214, mutabilidade em private_directory.rs 1042, função sem uso em inspection.rs 357 e oito chamadas drop com referência em package/authority/properties.rs 239–243, 274, 278 e package/authority.rs 2411. Nenhum aviso de telemetria. Não houve repetição das demais provas no produto nesta passagem.
