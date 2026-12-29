# AET-251 · Travas, máscara de sinais e processo pai

Pilotos isolados com limite rígido de 20 segundos. São controles do comportamento atual, sem Red.

- `flock` com processos independentes e descritor duplicado através do spawn: fechar sem destravar deixa a trava ocupada enquanto a cópia herdada existe. Destravar a libera.
- A máscara da thread volta ao valor anterior, separada da disposição do handler. O sinal é enviado ao processo, porque EVFILT_SIGNAL não vê o dirigido à thread.
- `follow_parent` encerra o filho quando o pai sai.

| Controle | Red | Green |
|---|---|---|
| R251-HOW1 test_lock_crosses_spawn | controle | 101554.ZjqKi9yG |
| R251-HOW2 test_thread_mask | controle | 101613.6PlvjYdV |
| R251-HOW3 test_parent_watch | controle | 101601.xgho9pZr |

O recibo 101559.DigP4S8e é erro do próprio teste, que usava `raise`. Não é Red de produto.

**Limites.** Não cobre volumes de rede nem outro usuário. **Reversão.** Remover o módulo de teste.
