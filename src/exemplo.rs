//! Exemplo embutido determinístico: dois logs fictícios do mesmo
//! projeto, para a demo, a interface e os testes de valores-âncora.
//!
//! Atual:    soma 100s, total 104s, gargalo `compilar` 58s (58%),
//!           cache 12/15 = 80%, mediana 8s, média 20s,
//!           34,615 builds/hora, pás a cada 10,4s.
//! Anterior: soma 93s, total 96s, cache 5/15 ≈ 33,3%.
//! Comparação: total +8s (+8,333%), 1 regressão (`compilar`
//! +16s, +38,095%), 1 melhoria (`dependencias` −14s, −77,778%),
//! 1 etapa nova (`lint`), nenhuma removida.

pub const LOG_ATUAL: &str = "\
# build atual — projeto fictício, log determinístico do Moinho
[etapa] dependencias: 4.0s (cache hit)
[etapa] compilar: 58.0s
[etapa] lint: 6.0s
[etapa] testar: 24.0s
[etapa] empacotar: 8.0s
cache: 12 hits, 3 misses
total: 104.0s
";

pub const LOG_ANTERIOR: &str = "\
# build anterior — mesmo projeto fictício, semana passada
[etapa] dependencias: 18.0s (cache miss)
[etapa] compilar: 42.0s
[etapa] testar: 25.0s
[etapa] empacotar: 8.0s
cache: 5 hits, 10 misses
total: 96.0s
";
