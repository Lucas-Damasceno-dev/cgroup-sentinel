# cgroup-sentinel 🛡️

Guardião de memória e daemon em Rust para Linux Cgroups v2 e PSI (Pressure Stall Information) com prevenção proativa do OOM Killer.

## 🚀 Funcionalidades

- **Inspeção de Cgroups v2:** Monitora `/sys/fs/cgroup/memory.current` e `memory.events` com zero overhead.
- **Leitura de Pressão PSI:** Acompanha a métrica de pressão de memória (`memory.pressure`) para prever travamentos antes do estouro.
- **Dashboard TUI:** Visualização em tempo real de gauges e gráficos de alocação de memória no terminal.

## 🛠️ Comandos

```bash
# Compilar binário release
make build

# Ver status pontual
./target/release/cgroup-sentinel status

# Iniciar dashboard TUI
./target/release/cgroup-sentinel dashboard

# Iniciar daemon em background com limiar customizado (ex: 80%)
./target/release/cgroup-sentinel daemon --threshold 0.80
```
