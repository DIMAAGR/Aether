# Método de engenharia gráfica

Determinação do mantenedor em 26/12/2026. Vale para toda mudança no Zephyr. Entender e medir vem antes de otimizar. Apps reais confirmam o resultado, e não guiam o desenvolvimento.

## Dez etapas de cada otimização

1. Apontar um comportamento que se possa medir.
2. Ler a documentação e o código envolvidos.
3. Escrever a hipótese, com o motivo.
4. Construir um teste isolado.
5. Medir como está hoje.
6. Implementar.
7. Medir de novo, nas mesmas condições.
8. Conferir a imagem e a semântica.
9. Rodar as regressões.
10. Registrar o resultado e a decisão, inclusive quando a hipótese cai.

**Não vale:** `sleep`, repetição sem critério, limite de tempo arbitrário, troca silenciosa de caminho, sincronização geral para esconder corrida, limitador global de quadros. **Não se aceita** ganho que traga imagem errada, quadro necessário perdido ou comportamento indefinido.

## Graus de certeza

Documentado, lido no código, provado em experimento, hipótese, ou interno e desconhecido. Todo texto técnico diz em qual está. O interior dos drivers da Apple não se inventa.

## Sete níveis de teste

| Nível | O que mede | Onde fica | Estado em 26/12/2026 |
| --- | --- | --- | --- |
| 1. Funções isoladas | Serialização, travas, cópias, estado | Testes de unidade e microtestes | Parcial |
| 2. Operações gráficas | Limpar, desenhar, subir, trocar | [graphics_bench](../../tests/differential/host/graphics_bench.py) | Pronta, matriz não executada |
| 3. Combinações | Disputa, agrupamento, sincronização | A mesma bancada | Falta caso com várias threads |
| 4. Módulos | Provedor, SurfaceFlinger, janela | `gles_stream`, `shared_frames`, testes de unidade | Parcial. Falta a janela |
| 5. Integração sintética | Do app à tela, com carga fixa | [Graphics Lab](../../tasks/220-graphics-lab.md) | Primeira versão, só no Android de referência |
| 6. Complexidade crescente | 1 a 10.000 elementos, cena por cena | Graphics Lab, `--suite scale` | Canvas e GLES. Faltam 3D, vídeo, várias janelas |
| 7. Apps reais | Compatibilidade e lacunas | [AET-154](../../tasks/README.md) | Só depois dos anteriores |

Falha achada em app real vira cena do laboratório antes da correção, sempre que der para isolar.

## Condições de medida

Mediana, p95, p99 e dispersão. Cache frio separado do quente. Mesma build, ordem ABBA, pelo menos cinco amostras. Registrar tamanho, pressão de memória, carga, bateria e estado térmico. Meta em nanossegundos só para o que não passa pelo kernel, pela GPU ou por outro processo. Um quadro de 30 ms não prova GPU lenta: primeiro se separa o tempo por etapa.

## Comparações

| Referência | Uso | Estado |
| --- | --- | --- |
| Galaxy S21 Ultra | Android físico | Falta conectar |
| Android de referência no emulador | Imagem correta. Os tempos não representam aparelho | Em uso |
| Metal puro no Mac M3 | Menor custo possível no mesmo hardware | Falta escrever |
| ANGLE sobre Metal, sem o Aether | Separar o custo da ANGLE do nosso | Falta escrever |
| Legacy e Zephyr | Antes e depois | Em uso |

Entre aparelhos diferentes, compara-se custo por etapa e imagem, nunca só quadros por segundo.
