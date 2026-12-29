# AET-241 · launcher local e confinamento dos workers

Base 82643d44. [Matriz e pilotos](tdd_launcher_host.md). Revisão de código sem consultar diretórios pessoais, iniciar processos de aplicativo, instalar bundles ou aplicar perfis. A autenticação da instalação permanece em core/app/activity. O launcher é uma interface opcional.

## [app_launcher.rs](../../../src/platforms/macos/app_launcher.rs)

| Método e linha | Custo, propriedade e decisão |
|---|---|
| codesign 18 | Manter executável absoluto, ambiente vazio, processo selado e falha propagada. Assinar o novo bundle, verificar seu resultado e verificar uma instalação reutilizada são operações sobre estados diferentes. |
| safe_label 32, info 40 | Manter limites em bytes, recusa de controles, separadores, prefixo oculto, sufixo app e direcionalidade imprópria. O XML escapa texto do rótulo e caminho. Pacote e identificador têm origem controlada pelo chamador. Existem temporários de lowercase e replace na publicação, fora da enumeração repetida. |
| build 69 | Manter criação privada antes do rename. icon::write 10–49 usa arquivo exclusivo, conversor selado, limite de tamanho e assinatura do formato. Falha de ícone remove Resources, sem mudar o contrato da assinatura. |
| same_launcher e compare 100–145 | Manter comparação de Info.plist, recurso esperado e executável em blocos, limites do arquivo instalado, nomes relativos e erro fechado na decisão de reuso. A assinatura ad hoc sozinha não distingue um launcher esperado. Não concluir que o teste autentica outros arquivos do diretório. |
| bundle_name 147, installed_icon 155 | Manter nomes limitados e digest discriminante. visual/container.rs 766–771 limita o hint a um componente de nome. presenter.rs 98 usa o resultado para imagem, não execução. Não transformar hint ou metadado de ícone em permissão. |
| identifier 165, notices_blocked 170 | Identificador por pacote, sem normalizar caixa. A preferência do launcher é lida ao consultar a permissão em visual/permission_choices.rs 64. Manter consulta dinâmica. Evitar repetir digest quando a operação já tem o mesmo material. |
| staging 174, ours 179 | O formato de staging é exato em private_files.rs 549. A leitura limitada aos primeiros 64 KiB busca dois trechos do plist e exige arquivo regular. É o critério atual de associação, sem equivalência com validação estrutural de plist, assinatura ou posse do pacote Android. Conservar os dois predicados e seu recorte de leitura em LH1. |
| folder 196 | Manter abertura de diretório sem seguir link final, ausência como None e propagação dos demais erros. |
| bundles 209, find 227 | LH1. private_files::entries 565 enumera em descrição independente e copia os nomes. open_directory 220–227 verifica grafia real, inclusive em volume sem distinção de caixa. O inventário materializa os pares de cada acerto e find retém os diretórios até terminar a varredura. Depois ordena todos os nomes em bytes só para devolver o menor. Evitar essa retenção e o sort sem escolher o primeiro elemento arbitrário. |
| remove 243 | Manter reclaim de resíduos e materialização de todos os pares antes da primeira remoção. private_files::remove_tree 456–478 verifica se o diretório nomeado continua sendo o mesmo. Nenhuma remoção por nome inventariado sem o diretório original. |
| publish 255 | Validar caminhos e pacote antes do digest. Preservar diretório pai, dono e modos, nonce, Held::exclusive, identidade do stage antes e depois da construção, rename exclusivo, assinatura para reuso e fallback determinístico. Reusar apenas derivação determinística se o digest já existe. |

Em visual/container.rs 700–724 o launcher sai antes do aplicativo. Na instalação 1061–1094 a falha em publicar o launcher deixa o pacote disponível pela CLI. O nome persistido é cosmético. A atualização por colisão pode remover a versão antiga antes de conseguir publicar a nova. Não promover substituição ou garantia transacional por inferência. A limpeza em publish confere identidade do temporário pelo caminho. A lógica de interrupção e concorrência continua a depender dos controles de staging e dos diretórios privados.

Em visual/administration.rs 189–204, installed_apps chama installed_app por pacote, que reenumera Applications. Para P pacotes e N entradas há até P vezes N inspeções. LH1 atua em uma busca por vez. Compartilhar um instantâneo entre pacotes mudaria a visibilidade de renomeios e desaparecimentos durante a operação e requer decisão no consumidor. Não manter um índice global, nem substituir a pesquisa pelo hint.

## [confinement.rs](../../../src/platforms/macos/confinement.rs)

| Método e linha | Custo, propriedade e decisão |
|---|---|
| literal 36 | Manter caminho absoluto, componentes normais, grafia idêntica ao reconstruído, limite de 1024 bytes, conjunto de caracteres e UTF-8. Essa fronteira não resolve symlinks. Canonicalização cabe ao compositor. |
| Profile::new 59, text 165 | Manter deny default e permissões básicas da própria execução. O texto emprestado não muda a autoridade. |
| rule 75 | LH2. Para cada concessão, revalida o caminho e depois cada ancestral, cria strings intermediárias para a regra de metadados e busca cada linha no perfil. Um caminho Unix absoluto já validado e normalizado tem ancestrais compostos de prefixos completos do mesmo texto. Manter a busca textual pela linha completa e a ordem descendente dos ancestrais, sem uma segunda tabela de concessões. |
| read 96, open_entry 102, write 135, deny 150, deny_prefix 155, prefix 161 | Manter diferenças entre literal, subpath e prefixo. Não fundir regras que reabrem apenas um caminho após negação. Em app_worker.rs 60–114 a ordem protege o armazenamento de vizinhos. |
| transient_entries 110 | Manter validação do diretório e escape de caracteres da expressão. O nome é padrão do dono, gerado em artd.rs 20. A concessão permite criar, ler e desvincular, sem escrita de dados. Não aceitar padrão fornecido pelo convidado. |
| later 141, offer 207, accept 226 | Manter classe restrita, exigência simultânea de caminho e extensão, cópia e liberação única do token. Em app_worker.rs 128–136 o processo supervisor só emite sob demanda pelo canal da sessão. linux/descriptors/volume/shared.rs 89–105 mantém fechado em ausência, WouldBlock ou erro e só marca acesso após aceite. Nenhum cache entre sessões. |
| apply 172, effective 237 | Manter teto de 64 KiB, cabeçalho de negação, CString, duração apenas da chamada nativa, gerenciamento de erro e verificação de EPERM. activity.rs 117–133 resolve o diretório temporário antes da restrição, exige sucesso antes de continuar e respeita a espera da Activity. A verificação local não prova cada regra de SBPL. |

O isolamento no host depende do kernel e da matriz de versões da ADR 079. A prova de texto não executa Seatbelt. Uma concessão de metadados omitida, repetida após uma negação ou movida para outro ponto pode alterar precedência. O oráculo deve comparar a sequência inteira, inclusive negações intercaladas e ancestral compartilhado.
