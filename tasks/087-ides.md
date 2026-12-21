# AET-087 — Validar o fluxo Flutter no VS Code e no Android Studio

**Estado** — Condicional.  
**Dependências** — [AET-051](051-flutter-debug.md).  
**Marco** — [M14 · Mapas e localização](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Confirmar que o VS Code, com a extensão Flutter, e o Android Studio listam o Aether como dispositivo, iniciam, recarregam e depuram a fixture sem configuração especial.

## Contexto

As IDEs usam o mesmo Flutter Tools e o ADB, então o que a [AET-051](051-flutter-debug.md) provar deve valer aqui. Esta tarefa confirma isso e registra as diferenças.

## Escopo

Seleção de dispositivo, run, hot reload, hot restart, breakpoint Dart e DevTools embutido.

## Fora de escopo

Depuração JDWP e nativa ([AET-052](052-jdwp-e-debug-nativo.md)).

## Critérios de aceitação

- [ ] Nas duas IDEs, em versões registradas, a fixture aparece, inicia, recarrega mantendo o estado e para num breakpoint Dart.
- [ ] Cada incompatibilidade é registrada com a operação ADB ou VM Service envolvida.

## Estratégia de testes

Roteiro manual com evidência e versões fixadas.

## Riscos

As IDEs usam operações fora do inventário da AET-084.

## Limitações

Versões testadas apenas.

## Referências

[Ferramentas Android](../docs/research/ferramentas-android.md)
