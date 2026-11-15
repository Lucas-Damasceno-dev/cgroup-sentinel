# cgroup-sentinel 🛡️

Guardião de memória e daemon em Rust para Linux Cgroups v2 e PSI (Pressure Stall Information) com prevenção proativa do OOM Killer.

## 🚀 Funcionalidades

- **Resolução Dinâmica de Cgroups v2:** Descobre a fatia cgroup real do processo via `/proc/self/cgroup` e `/sys/fs/cgroup/<path>`, com fallback gracioso para a memória física do sistema (`sysinfo`) quando executado no nó raiz ou em contêineres sem hierarquia delegada.
- **Leitura Real de Pressão PSI:** Extrai a métrica real de estresse de memória (`avg10`) via `/proc/pressure/memory` ou `memory.pressure`, sem métricas fantasmas.
- **Prevenção Concorrente & Resiliência:** Funções puras imunes a divisão por zero, `NaN` ou estouro de limites (`safe_memory_ratio`), eliminando crashes em `f64::clamp`.
- **Encerramento Gracioso (Graceful Shutdown):** Captura `SIGINT` e `SIGTERM` via `signal-hook` com desligamento ordenado do daemon.
- **TerminalGuard RAII:** Proteção completa de TTY via RAII e panic hook customizado, garantindo restauração do modo raw, alternate screen e visibilidade do cursor em qualquer cenário de erro ou interrupção.
- **Normalização de Limiares:** Aceita valores fracionários (`0.85`) ou percentuais (`85.0`), com validação rigorosa de intervalos `(0.0, 100.0]`.

## 🛠️ Comandos

```bash
# Compilar binário release
make build

# Ver status pontual de memória do cgroup
./target/release/cgroup-sentinel status

# Iniciar dashboard TUI interativo (com TerminalGuard)
./target/release/cgroup-sentinel dashboard

# Iniciar daemon em background com limiar customizado (ex: 85% ou 0.85)
./target/release/cgroup-sentinel daemon --threshold 85
```

## 🧪 Testes Automatizados

```bash
# Executar todos os testes com agy-hub build-gate
agy-hub build-gate -- cargo test --all-targets
```
