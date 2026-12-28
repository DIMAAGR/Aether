# Container AET v1

Especificação do diretório `<pacote>.aet`. Entrega da [AET-072](../../tasks/072-especificacao-aet.md), sobre os [ADR 009](../decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) e [ADR 093](../decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). O leitor fica em `src/subsystems/environment` e usa somente o sistema de arquivos.

O container guarda um app instalado. Ele não é uma sandbox, não autoriza execução e não contém o runtime. A integridade detecta corrupção. Quem pode reescrever a pasta também pode reescrever o manifest (questão QA4), por isso a sessão autentica o APK de novo.

## Áreas

| Área | Obrigatória | Quem muda | Conteúdo |
| --- | --- | --- | --- |
| `manifest.json` | Sim | Só uma transação | Identidade e geração ativa |
| `package/` | Sim | Imutável por geração | APK original, sem alteração |
| `data/` | Não | A sessão | Volume Android do app e a prova de origem das configurações. Contém os dados do usuário |
| `runtime/` | Não | A sessão | Cópia do APK e recibos, refeitos a partir de `package/` e `data/`. Em containers anteriores à AET-076, contém também o volume |
| `launcher-name` | Não | Instalação | Nome do `.app` publicado. Dica visual, nunca usada para autorizar |
| `native/`, `metadata/`, `resources/` | Não | Reservadas | Sem uso na v1. Precisam ser diretórios, nunca links |
| `.prepare-*` | Não | Preparação em andamento | Descartável. Quem prepara segura a trava |

Outros nomes na raiz são ignorados, porque o Finder cria arquivos próprios.

## Manifest

Objeto JSON em UTF-8 com até 16 KiB.

| Campo | Desde | Regra | Motivo |
| --- | --- | --- | --- |
| `schema` | 1.0 | `"maior.menor"` | Lido primeiro. Nenhum outro campo de um maior desconhecido é interpretado |
| `package` | 1.0 | Nome de pacote Android, até 230 bytes | Vira nome de pasta e precisa caber com a extensão |
| `base` | 1.0 | Caminho do APK ativo | Ver regras de caminho |
| `sha256` | 1.0 | 64 dígitos hexadecimais minúsculos | Liga o manifest ao conteúdo. Uma só grafia por valor |
| `instance_id` | 1.1 | 32 dígitos hexadecimais | Estável entre atualizações. Repetido em duas pastas indica cópia |
| `generation` | 1.1 | Inteiro a partir de 1 | A atualização cria outra geração sem tocar na ativa |
| `version_code` | 1.1 | Inteiro de 64 bits | Comparado ao APK |
| `version_name` | 1.1 | Texto ou `null` | Comparado ao APK |
| `signers`, `lineage` | 1.1 | Listas de SHA-256 de certificados | Continuidade em atualizações. Vazias em pacote só com v1, que é armazenado e nunca executado |
| `abis` | 1.1 | Lista de nomes | Comparada ao APK |
| `installed_at` | 1.1 | Segundos desde 1970 | Mostrado na lista |
| `install_source` | 1.2 | Objeto opcional (`initiating`, `originating`, `installing`, `update_owner`, `package_source` em `0..=5`) | Procedência real de instalação por terceiros (ADR 107 / AET-205); ausente em `1.1` e instalações manuais |
| `splits` | 1.4 | Lista de `{name, sha256}`, em ordem de nome, de 1 a 64 itens | Os outros APKs do app ([ADR 119](../decisions/decisoes.md#adr-119--app-entregue-em-vários-apks)). Cada um fica ao lado do base, como `split_<nome>.apk`. Ausente em app de um APK só |

```json
{"schema":"1.1","package":"dev.aether.probe","base":"package/base.apk","sha256":"f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154","instance_id":"00112233445566778899aabbccddeeff","generation":1,"version_code":1,"version_name":"1.0","signers":[],"lineage":[],"abis":["arm64-v8a"],"installed_at":1798000000}
```

## Regras

1. **Versão.** Um maior desconhecido é recusado. Um menor mais novo é lido com os campos conhecidos, e os demais nomes são listados sem interpretação. Em uma versão conhecida, campo ausente ou desconhecido é erro. A 1.0 continua válida e equivale à geração 1.
2. **JSON estrito.** Nomes repetidos são recusados, porque dois leitores poderiam ver valores diferentes. O aninhamento é limitado.
3. **Caminho.** `base` é relativo, começa em `package/`, tem dois ou três componentes e termina em `.apk`. Cada componente usa letras minúsculas, dígitos, `.`, `_` e `-`, sem ponto no início ou no fim. Assim não há `..`, caminho absoluto, separador do Windows nem dois nomes iguais em disco sem distinção de maiúsculas.
4. **Links.** Nenhum link simbólico é seguido, nem um que aponte para dentro do container. Vale para a própria pasta, o manifest, as áreas e cada componente de `base`.
5. **Ordem.** Manifest e caminhos são resolvidos antes de ler qualquer byte do APK. A primeira regra violada encerra a validação.
6. **Integridade.** O SHA-256 do arquivo é igual ao do manifest. O inventário do APK respeita os limites da [AET-020](../../tasks/020-inventario-apk.md), e pacote, versão e ABIs coincidem.
7. **Gerações.** A primeira fica em `package/base.apk`. A geração `n` seguinte fica em `package/<n>/base.apk`. A troca do manifest por renomeação atômica ativa a nova.

## Posição

`Applications/<pacote>.place` guarda o número da pasta do container no APFS, como alvo de um link simbólico que nunca é seguido. Por ele o Aether acha um container movido e distingue uma cópia ([AET-078](../../tasks/078-abertura-aet.md)). Não autoriza execução.

## Travas

A sessão segura uma trava compartilhada na pasta do container. Remover e atualizar exigem a exclusiva. O kernel solta a trava quando o processo termina, inclusive após queda.

## Inspeção

`aether inspect <pasta.aet>` não executa código nem altera a pasta.

| Resultado | Código | Significado |
| --- | --- | --- |
| verificado | 0 | Todas as regras conferidas. A assinatura não é conferida aqui |
| incompatível | 3 | Uma regra foi violada, com o nome dela no diagnóstico |
| indeterminado | 7 | O host recusou a leitura. Nada foi provado sobre o container |

A inspeção é um relatório. A sessão não confia nela e relê o manifest e o APK por descritores próprios.
