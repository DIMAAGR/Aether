# AET-051 — Provar Flutter Tools, hot reload e DevTools

**Estado** — Condicional.  
**Dependências** — [AET-049](049-logcat-e-portas.md), [AET-050](050-flutter-apk-release.md), [AET-026](026-jit-memoria-executavel.md).  
**Marco** — [M14 · Mapas e localização](../docs/roadmap/roadmap.md#provas-incrementais)

## Entrega

Testar o fluxo de desenvolvimento com um APK Flutter debug e ferramentas Android fixadas.

## Critérios de conclusão

- [ ] O Flutter Tools identifica o destino, instala e abre a fixture, e o hot reload muda a UI mantendo um estado observável.
- [ ] Conectar DevTools no perfil autorizado e confirmar encerramento sem canais órfãos.
- [ ] `flutter devices`, `flutter run`, `flutter attach`, hot reload e hot restart funcionam sem modificar o Flutter SDK nem o projeto, com versões registradas.
- [ ] O Dart VM Service fica acessível só pelo encaminhamento autorizado da [AET-049](049-logcat-e-portas.md).

O build debug do Flutter executa o Dart em JIT, por isso a dependência da [AET-026](026-jit-memoria-executavel.md). O caminho crítico até o primeiro `flutter run` está em [Aplicativos §10](../docs/architecture/aplicativos.md#10-caminhos-críticos).

[Referência de escopo](../docs/research/ferramentas-android.md)
