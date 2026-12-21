# AET-144 · Projeções privadas e objetos VM de arquivo

21/12/2026 · recorte de investigação S3/S4 independente, macOS ARM64, branch quickcore/aet-169.

## Fluxo real e inventário

- A composição pública do Core separa `catalog::admit`, `visual_request::admit_direct`, `app_worker::InitialActivity::prepare` e `DirectLaunch::reserve`/abertura. O app usa sua instalação e canais autorizados, e o domínio Binder mantém identidade e revogação próprias. O LAB histórico usa `tools/android_session/session.py::exercise_readiness` e `stage_role_apex`/prepare_installer.
- `snapshot::create` clona a base property-snapshot para system/installer/app e copia as áreas de propriedade específicas, com READY e SERIAL do system nas outras duas. `role_apex::stage` clona árvores dos módulos verificados, usa records/digests e publica inventários; `app_snapshot::Projection::freeze` associa os JARs permitidos ao mesmo manifesto verificado, `app_snapshot::create` cria a imagem do app, clona os JARs/JNI selecionados e verifica SHA, clona o APK admitido. `platforms/macos/private_files.rs:518–554` usa fclonefileat/clonefileat, sem hardlink ou transferência de FD. O worker segue seu próprio perfil. O ART imageless usa -Xnoimage-dex2oat e caminho inexistente no perfil (m03.rs:2243–2244); não há boot image a contabilizar.
- Lote Q próprio fixado `20261221-033356-290d2b539d/counter-q/activity-8227794a2eb31a555809dd2da5b7823d`: manifestos publicam 109 arquivos de /apex,/system,/system_ext,/vendor no system (162.945.305 bytes materiais) e 68 no app (73.314.875). 68 caminhos coincidem, 67 têm digest declarado igual e 67 são arquivos regulares de inodes distintos (73.301.314 bytes). Uma entrada tem digest diferente. A própria evidência reuse-apex: 71 objetos, 172.830.936 bytes SHA; reuse-app 9 objetos, 3.413.757 bytes SHA. São bytes processados pela verificação, não páginas residentes. Medir a identidade dos arquivos sem ler conteúdo privado. 
- `session_usage::shared_bytes` usa PROC_PIDREGIONINFO e chave efêmera (obj_id,offset,size) por processo, segundo maior número de páginas compartilhadas/residentes, máximo por objeto. O SDK define `proc_regioninfo` de 96 bytes com pri_pages_resident, pri_shared_pages_resident, pri_private_pages_resident, share_mode e pri_obj_id. Igualdade de digest ou APFS clone não determina a identidade VM; os totais de footprint não têm decomposição aditiva. Ver [AET-146](../146/memoria-build90.md).

## Plano local

Fixture C host própria: arquivo 8 MiB em APFS, inicializado deterministicamente, 0400, clonefile em nome exclusivo e stat com inodes distintos. Dois filhos próprios abrem separadamente em O_RDONLY e mapeiam toda a extensão MAP_PRIVATE/PROT_READ. Cada página é tocada uma vez e o checksum de amostra é confirmado. Pai recebe identidade de mapeamento pelo socket privado de cada filho; PROC_PIDREGIONINFO somente dos dois filhos vivos, tamanho e endereço efetivo conferidos. Registrar contadores de páginas, share_mode, comparação de obj_id e estimativa do mesmo recorte da AET-146, sem exportar endereços. Comparar dois braços: dois descritores do mesmo inode, dois inodes clone. Após leitura conjunta, recolher o primeiro e confirmar que o segundo mantém conteúdo e encerra. Repetir ambos em ordem inversa. Se acesso a proc_pidinfo faltar, reportar erro, não converter para zero. Não medir p95, pressão, economia de footprint ou capacidade de dois apps por esta fixture. Nenhuma mudança na composição Core ou no confinamento. Reversão remove a fixture e instrumento. 

## Resultado

macOS 27.0 ARM64 (26A428), APFS local, clang SDK do host. Build inicial `023726.5KTeoCq8` falhou por include VM_PROT_READ, corrigido com mach/vm_prot.h. Build e execução `023737.mB1hexl8` / `023737.oPglSUJL` exit0. Depois de tornar obrigatória a presença do obj_id para não converter indisponível em zero, build `023813.aGOuJiwy`, execução `023813.EwUIiuM0`, inventário `023813.3uhmGVX9`, todos exit0. O inventário declara explicitamente 0 inodes compartilhados dos 67 caminhos de digest comum e identifica o único digest distinto em /apex/apex-info-list.xml. Log próprio do app (activity-probe.stderr:248–249) confirma imageless fallback.

| Braço | Mesmo objeto nas duas vistas | Residente por vista | Shared por vista | Private por vista | Estimativa de interseção |
|---|---:|---:|---:|---:|---:|
| Reopen 1 | sim | 512/512 páginas | 512/512 | 0/0 | 8.388.608 B |
| Clone 1 | não | 512/512 páginas | 512/512 | 0/0 | 0 B |
| Clone 2 | não | 512/512 páginas | 512/512 | 0/0 | 0 B |
| Reopen 2 | sim | 512/512 páginas | 512/512 | 0/0 | 8.388.608 B |

Todos page=16384, checksum=63776, modes=1/1 (SM_COW), ref_count=3/3 para reopen e 2/2 para clone. Primeiro filho retirado, segundo confirmou conteúdo sem mudança e foi recolhido, insumos temporários removidos. O contador shared de cada vista, isolado, retorna 512 em ambos os braços. A equivalência do objeto VM distingue os dois casos para esse recorte, e não estima pressão ou footprint de ART. O mesmo inode é candidato concreto a compartilhamento de páginas públicas adquiridas com prova imutável, ainda condicionado a segurança de aquisição e exposição por papel; nenhuma mudança no runtime.

Reprodução a partir da raiz:
```sh
work=$(mktemp -d target/aet144-proj-XXXXXX)
clang -std=c11 -Wall -Wextra -Werror -O2 tasks/evidencias/144/projection_vm.c -o "$work/projection_vm"
"$work/projection_vm" "$work/source" "$work/clone"
python3 -B tasks/evidencias/144/projection_inventory.py target/differential/suites/aet-169/20261221-033356-290d2b539d/counter-q/activity-8227794a2eb31a555809dd2da5b7823d
```

## Segundo recorte de 21/12 · Aquisição da mesma versão pelo dono

`core/app/worker/artifact.rs::Artifact::open_with` abre O_RDONLY|O_NOFOLLOW|O_NONBLOCK, confere EoF/limites SHA, e `finish` verifica dev/ino/tamanho/nlink/mode/uid/ctime/mtime no descritor e na entrada, retira nonblocking e rebobina. O teste existente `descriptor_survives_rename_but_inflight_updates_are_refused` preserva leitor antigo e recusa troca no meio da aquisição; 3/3 artifact em lib 858/30 `022630.TvMU3WzD`. `m03::verified_classpath_file` usa esse caminho e publica o FD verificado no Linux convidado, por exemplo framework.jar e Conscrypt, enquanto o estágio garante que os bytes permanecem imutáveis. A prova de SHA individual não substitui custódia/imutabilidade durante todo o uso, nem as concessões de papel. Não introduzir cache, novo serviço ou direito de escrita.

Plano local: duas aquisições independentes do mesmo arquivo público próprio, SHA fixo, mesmo dev/ino, offsets independentes, tentativa de escrita pelo FD recusada; trocar entrada por nova versão (SHA antigo recusado, novo explícito aceito, inodes distintos). Leitores antigos mantêm bytes e o segundo sobrevive à retirada do primeiro. Confirmar `finish` recusa hardlink alterado durante aquisição, reutilizando same_version. Testar controle no módulo Artifact, sem Aether Android ou mudar código de produção; não inferir compartilhamento de estado privado. Candidato futuro é adquirir uma versão imutável de arquivo público por papel e compartilhar o mesmo inode verificado dentro do domínio, com a custódia de publicação e a concessão de cada processo explícitas. Não mudar cópia atual até provar impossibilidade de mutação durante a concessão e ciclos de revogação S5/S6. Reversão remove somente o teste.

**Resultado:** `030608.DXCAcvey` 4/4 Artifact, exit0. A nova fixture confirmou mesma versão/inode em duas aberturas RO independentes, cursor isolado e escrita recusada; entrada substituída só admite SHA novo, sobrevivente lê original depois de fechar primeiro, hardlink durante aquisição recusado. Não concede imutabilidade pós-aquisição contra escritor do host; a custódia e a revogação reais continuam dependentes do plano.

## Terceiro recorte de 21/12 · Vista RO de backing anônimo

A plataforma já possui `memory/file.rs::shared_memory(length, reader)` usada por Binder/ashmem/graphics: criação shm O_EXCL, abre descrição O_RDONLY distinta antes de remover o nome, dimensiona após unlink e confirma `readonly_shm` (tipo shm, nlink0, tamanho e flags) no descritor. Não é necessário novo registro para testar retirada do escritor. S4 exige não prometer imutabilidade de arquivo APFS enquanto host puder alterá-lo; este controle avalia a alternativa de objeto próprio sem nome e sem escritor restante, na infraestrutura existente. O custo de copiar bytes para shm, diferença de residência e desempenho frente a mapeamento de arquivo ainda não estão medidos. Não substituir projeções públicas em produção.

Plano local: usando uma página própria, mapear writer RW compartilhado e escrever marcadores, retirar mapa e fechar descritor writer, confirmar vista RO e ausência de nome, tentar set_len e MAP_SHARED RW pela vista (ambos recusados), duas aquisições/mapas RO em reservas independentes, retirar primeiro descritor/mapa e verificar sobrevivente íntegro, duplicar a vista sobrevivente para reativação e recolher todos. Reusar `Reservation` e `file::map` em teste do dono Darwin, indicar limites no unsafe, sem mapping executável, processo externo ou mudança de permissão. Não atribuir estabilidade a um host que retém um writer; o teste possui todos os descritores. Resultado serve ao planejamento AET-144 S4/S6, sem medir escala/footprint nem concluir critérios globais. Reversão remove somente teste.

**Resultado:** 2/2 `040639.6vYs6GSL`; Clippy `040647.SufrBTEo` recusou comentário unsafe fora da expressão após rustfmt, corrigido. Versão final 2/2 `040735.DhwykoC6`, Clippy counter-audit `040740.cbLtCNbf` e produção `040742.vhtbST3p`, exit0. Writer e único mapa RW retirados; RO shm confirmado nlink0, ftruncate recusado, MAP_SHARED RW EACCES/EPERM; duas vistas em reservas distintas preservaram bytes da primeira/última posição e, após primeira retirada, sobrevivente permitiu terceira vista RO. Todos os mapas e descritores são próprios e retirados por RAII. Não comprova redução de residência de projeções estáticas nem segurança contra escritor host ainda vivo.
