# AET-250 · uma só seleção de componentes sob pressão

`ComponentTable::apply_pressure` repetia o mesmo laço de suspensão para Warning e Critical. `suspend_idle` guarda o laço, e cada nível fornece só a condição de elegibilidade. Seleção, ordem, contagem e ação devolvida são as mesmas. O chamador continua sendo `apply_pressure` de `src/subsystems/zephyr/runtime.rs`.

O caso `tests.reconstrucao.zephyr_pressure.ZephyrPressure.test_selection` (R250-PRESS1) verifica a seleção nos dois níveis e exige um único ponto de suspensão no fonte. Red 102308.ILlHcBLa (dois pontos), Green 102308.3XV0IFvo, repetição final 150614.IzGtUAPt, com prefixo `run-20261229-`. O Red é estrutural: não havia defeito de comportamento nem há ganho de tempo alegado. Reverter é devolver os dois laços ao método.
