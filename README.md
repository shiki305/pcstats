# undervolt e visualizador de temperatura e uso

Monitor de hardware para Windows (AMD Ryzen + NVIDIA): mostra temperaturas, uso,
clocks e potência numa janela própria e num overlay fino sobre o jogo — e aplica,
**por clique explícito**, um perfil manual e estático de clock e tensão na CPU e
um teto de potência na GPU.

Licença: MIT. 100% Rust; nenhum componente .NET.

## O que ele faz

| Página | Conteúdo |
|---|---|
| Painel | números principais das três partes, com medidores e mini-gráficos |
| Processador | temperatura, clock, tensão, potência e uso, mais o cartão **UNDERVOLT** |
| Placa de vídeo | temperatura, uso, clock, memória, ventoinha e o cartão **LIMITE DE POTÊNCIA** |
| Perfis | combinações salvas de clock, tensão e teto de potência |
| Memória | usada, total e percentual |
| Histórico | gráficos de temperatura, potência e uso, com mínima, média e máxima |
| Config | atalho do overlay, trava, bandeja e o registro em CSV |
| Sobre | de onde vem cada leitura e o que é escrito no hardware |

Cada métrica é independente: se uma não estiver disponível, ela aparece como `—`
e as outras continuam atualizando.

## Leituras — marcos 1 a 3

| Grupo | Métrica | Fonte |
|---|---|---|
| CPU | temperatura de pacote (`Tctl`/`Tdie`) | SMN `0x00059800` via PawnIO |
| CPU | clock e tensão | MSR `0xC0010293` |
| CPU | potência de pacote | MSR `0xC001029B` (delta do contador de energia) |
| CPU | uso | PDH `% Processor Utility`, limitado a 100% |
| GPU | temperatura, uso, clock, potência, ventoinha | NVML |
| GPU | VRAM usada/total e temperatura de memória, quando a placa informa | NVML |
| RAM | usada/total | `GlobalMemoryStatusEx` |

O histórico guarda uma amostra por segundo, até uma hora (3.600 pontos).

### Detecção de limitação

O cartão do processador avisa quando o clock está baixo **por um motivo**:

- temperatura de pacote a partir de **90 °C** → limitação térmica;
- clock abaixo de **3.600 MHz** com mais de **50%** de carga e abaixo de **80 °C**
  → o limite é potência ou corrente (PPT/TDC/EDC), não a temperatura.

## Escrita — marco 5 (fase 2)

Duas telas escrevem no hardware, e **só com um clique**:

- **Undervolt estático (CPU)** — um clock em MHz e uma tensão em mV, via SMU
  (mailbox MP1, módulo `RyzenSMU`), com 6,25 mV de passo (o passo do SVI2, o
  mesmo que o Ryzen Master usa). Presets de fábrica do projeto:
  4200 MHz @ 1,175 V · 4000 MHz @ 1,075 V · 3800 MHz @ 1,000 V.
- **Limite de potência (GPU)** — um teto em watts, via NVML, dentro da faixa que
  a própria placa informa.

Regras que valem para as duas:

- Nada é aplicado sozinho, nem ao abrir o programa, nem no boot.
- Depois de *Aplicar*, um cronômetro de **15 segundos** aparece nos cartões. Sem
  clicar em *Manter*, o ajuste volta ao normal sozinho — inclusive ao fechar a
  janela. É a rede de segurança para uma tensão baixa demais.
- *Restaurar* devolve o padrão na hora.
- Nada é gravado em SPI flash, EC ou NVRAM: o ajuste vive no SMU/MSR, é volátil e
  some no power cycle.

Fora do escopo, de propósito: Curve Optimizer e limites PPT/TDC/EDC.

## Perfis, histórico, registro e bandeja — marco 6

- **Perfis** (`%APPDATA%\pc-monitor\profiles.txt`): nome, clock, tensão e teto de
  potência. *Salvar atual* guarda o que está nos campos; *Aplicar* liga os dois de
  uma vez, com a mesma contagem de 15 segundos.
- **Registro em CSV** (`%APPDATA%\pc-monitor\registro.csv`, ligado na Config):
  uma linha por segundo, com `;` como separador e vírgula decimal, no formato
  `hora;cpu_temp;cpu_clock;cpu_volts;cpu_watts;cpu_uso;gpu_temp;gpu_uso;gpu_watts;ram_uso;vram_uso;limite`.
  Ao passar de 5 MB, o arquivo atual vira `registro.antigo.csv` e um novo começa.
- **Bandeja**: o ícone perto do relógio tem *Mostrar janela*, *Mostrar ou ocultar
  o overlay* e *Sair*. Fechar ou minimizar a janela esconde o programa na bandeja
  e ele segue
  lendo; só o *Sair* encerra (e devolve CPU e GPU ao padrão).
- **Overlay**: uma barra fina sobre o jogo, arrastável, com trava e menu nativo do
  Windows no botão direito. Aberta e fechada pelo atalho (`Ctrl+Alt+O` por
  padrão, trocável na Config) ou pelos dois botões de olho na barra lateral.

## Pré-requisitos

- **PawnIO instalado** a partir de <https://pawnio.eu>. O driver é assinado e é o
  mesmo que o LibreHardwareMonitor usa. Não redistribuímos o driver.
- **Processo elevado para os sensores da CPU.** O PawnIO só aceita um cliente
  administrador; sem ele, `pawnio_open` devolve `E_ACCESSDENIED`
  (`0x80070005`) e a janela mostra "sem administrador". GPU e RAM funcionam sem
  elevação.
- **Driver NVIDIA instalado** (o `nvml.dll` vem com ele).

## Executar

```powershell
cargo build --release -p pc-monitor
Start-Process '.\target\release\pc-monitor.exe' -Verb RunAs
```

O manifesto embutido já pede elevação, então o `RunAs` é só para o build atual
sair elevado; sem ele, a janela abre igual, sem as leituras de CPU.

## Instalador

```powershell
cargo build --release -p pc-monitor
makensis installer\pc-monitor.nsi
```

Sai `target\release\pc-monitor-0.1.0-setup.exe`. O script instala o executável,
a licença, as notas de terceiros e o README em `%ProgramFiles%\pc-monitor`,
registra a desinstalação em *Aplicativos e recursos*, cria atalhos e, se o PawnIO
não estiver presente, avisa e oferece a página do driver antes de continuar.
O desinstalador pergunta antes de apagar os arquivos de `%APPDATA%\pc-monitor`.

Requer o [NSIS 3](https://nsis.sourceforge.io/) para gerar o pacote; o programa
em si não precisa dele. Se o `makensis` não estiver no PATH, use o caminho
completo:

```powershell
& "${env:ProgramFiles(x86)}\NSIS\makensis.exe" installer\pc-monitor.nsi
```

## Probes de validação

| Binário | O que faz | Precisa de admin? |
|---|---|---|
| `tctl-probe` | cinco leituras de `Tctl/Tdie`, para comparar com o HWiNFO | sim |
| `nvml-probe` | uma leitura de tudo que a GPU informa | não |
| `status-probe` | uma linha por segundo com todas as métricas, no terminal | sim para a CPU |
| `smu-probe` | relata qual mailbox SMU responde nesta CPU | sim |
| `oc-probe` | testa qual mailbox aceita os comandos de clock e tensão estáticos | sim |

```powershell
cargo run -p tctl-probe
cargo run -p nvml-probe
cargo run -p status-probe
cargo run -p smu-probe
cargo run -p oc-probe
```

## Estrutura

| Crate | Papel |
|---|---|
| `pawnio` | FFI segura para `PawnIOLib.dll`; carrega um módulo e chama `ioctl_*` |
| `pawnio-modules` | Os módulos oficiais `AMDFamily17.bin` e `RyzenSMU.bin`, embutidos |
| `sensor-ryzen` | Temperatura, clock, tensão e potência do Ryzen |
| `sensor-nvml` | GPU e VRAM via NVML, incluindo o teto de potência |
| `sensor-cpu-use` | Uso de CPU via PDH |
| `sensor-memory` | Memória física via `GlobalMemoryStatusEx` |
| `sensor-hub` | Junta tudo num `Snapshot`, roda a coleta numa thread e monta a linha do CSV |
| `ryzen-tune` | A escrita estática no SMU e a codificação SVI2 |
| `lucide` | Geometria dos ícones, com desenho próprio |
| `pc-monitor` | A janela egui, o overlay, a bandeja e o instalador |
| `tctl-probe`, `nvml-probe`, `status-probe` | Binários de validação |
| `smu-probe`, `oc-probe` | Probes do mailbox SMU, usados para achar a ordem dos comandos |

## Regras do projeto

- **Degrada, nunca crasha.** Driver ausente, IOCTL recusado ou mutex ocupado
  viram um erro tratado e o sensor aparece como indisponível.
- **Escrita é sempre manual.** Nada é aplicado sozinho, em momento algum. Após um
  boot, o estado é limpo e o app não escreve até um clique explícito.
- **Sem escrita persistente.** Nenhum caminho escreve em SPI flash, EC ou NVRAM.
- **`Access_PCI` respeitado.** Toda leitura de SMN segura o mutex
  `Global\Access_PCI` para não corromper leituras do HWiNFO ou do LHM.

## Testes

```powershell
cargo test -p lucide -p sensor-ryzen -p sensor-hub -p ryzen-tune
```

O crate `pc-monitor` não tem testes executáveis: o manifesto de elevação é
embutido em todo binário, e o binário de teste herda a exigência de
administrador. Por isso a lógica pura (decodificação, detecção de limitação e a
linha do CSV) mora nos crates de sensor, onde é testada.
