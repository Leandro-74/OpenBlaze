<h1 align="center">OpenBlaze</h1>

<p align="center">
  Ferramentas desktop de código aberto para relógios Zeblaze e FitCloudPro, escritas em Rust.
</p>

<p align="center">
  <a href="https://github.com/Leandro-74/OpenBlaze">English</a> | <a href="README.pt-BR.md">Português</a>
</p>

> ⚠️ O OpenBlaze é não oficial e experimental. Ele não tem vínculo com a Zeblaze ou a Topstep. Use por sua conta e risco.

## Sobre

O OpenBlaze é um cliente desktop para relógios BLE que usam o ecossistema FitCloudPro, com o Zeblaze GTR 3 Pro como dispositivo de referência. Ele existe porque o aplicativo oficial é exclusivo para celular e fechado. O projeto estuda o protocolo de forma aberta e cria ferramentas para inspecionar o relógio, começando pela descoberta BLE e por um dump completo de GATT.

O código é um workspace Rust com uma biblioteca central independente de hardware, uma ferramenta de linha de comando e um aplicativo desktop. A camada de protocolo é testada sem hardware Bluetooth.

## Recursos

- Procurar periféricos BLE próximos e filtrar por nome, endereço ou intensidade do sinal.
- Conectar a um relógio e listar todos os serviços, características, propriedades e descritores GATT.
- Ler características, mostrar valores em hex e UTF-8 e decodificar dados do pedômetro WeChat.
- Monitorar notificações ao vivo, remontar quadros FitCloudPro L1/L2, confirmar quadros de dados, decodificar eventos nomeados do relógio e controlar mídia do desktop opcionalmente.
- Salvar snapshots do pedômetro em um histórico local de saúde, resumir a evolução dos passos e exportar CSV ou JSON.
- Enviar quadros FitCloudPro com CRC-16/ARC e capturar respostas opcionalmente.
- Escrever dados hex com proteção contra escritas acidentais em OTA e DFU.
- Exportar resultados em JSON.
- Montar mensagens FitCloudPro com uma camada de protocolo pura coberta por testes unitários.
- Monitorar notificações ao vivo no aplicativo desktop, confirmar quadros FitCloudPro, ignorar eventos retransmitidos e mostrar eventos do relógio.
- Sincronizar o pedômetro do relógio pelo aplicativo desktop e manter um histórico local de saúde.

## Requisitos

- Rust 1.89 ou superior, com Cargo.
- Windows 10 ou 11, ou uma distribuição Linux com BlueZ.
- Um adaptador Bluetooth Low Energy.

### Nota para Linux

O `btleplug` usa o BlueZ por D-Bus no Linux. Instale os cabeçalhos de desenvolvimento antes de compilar.

```bash
# Arch Linux
sudo pacman -S --needed base-devel pkg-config dbus

# Debian e Ubuntu
sudo apt install build-essential pkg-config libdbus-1-dev
```

O controle do desktop usa utilitários opcionais quando estão instalados:

- `playerctl` para play/pause, próxima e anterior.
- `wpctl` do WirePlumber, ou `pactl` do PulseAudio, para volume.
- `notify-send` do libnotify para alertas de encontrar telefone.

Instale com o gerenciador de pacotes da sua distribuição. No Arch Linux, os pacotes correspondentes são `playerctl`, `wireplumber`, `pulseaudio` para `pactl` e `libnotify`.

## Instalação

```bash
git clone https://github.com/Leandro-74/OpenBlaze.git
cd OpenBlaze
cargo build --release
```

## Uso

Listar dispositivos BLE próximos:

```bash
cargo run -p openblaze-cli -- scan
```

Inspecionar o perfil GATT de um dispositivo:

```bash
cargo run -p openblaze-cli -- inspect --address AA:BB:CC:DD:EE:FF
```

Filtrar uma busca e mostrar JSON:

```bash
cargo run -p openblaze-cli -- scan --name gtr --min-rssi -70
cargo run -p openblaze-cli -- scan --json
```

Ler uma característica:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --characteristic 0000fea1-0000-1000-8000-00805f9b34fb
```

Ler todas as características que aceitam leitura:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --all-readable
```

Valores de características sensíveis são omitidos por padrão. Inclua-os explicitamente:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --all-readable --include-sensitive
```

Monitorar notificações por dez segundos:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10
```

Monitorar, decodificar quadros e confirmá-los:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10 --ack
```

Monitorar e controlar a mídia do desktop pelos eventos do relógio:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 30 --control-desktop
```

`--control-desktop` confirma quadros de dados automaticamente para o relógio parar de retransmiti-los. Um número de sequência retransmitido ainda é confirmado, mas não repete a ação no desktop.

Salvar um snapshot do pedômetro e mostrar a diferença de passos:

```bash
cargo run -p openblaze-cli -- sync-health --name "GTR 3 Pro"
```

Resumir o histórico local:

```bash
cargo run -p openblaze-cli -- health-summary
```

Exportar o histórico como CSV ou JSON:

```bash
cargo run -p openblaze-cli -- export-health --format csv --output health.csv
cargo run -p openblaze-cli -- export-health --format json
```

O histórico de saúde é armazenado como JSON Lines. Por padrão, ele fica no diretório de dados da plataforma; defina `OPENBLAZE_DATA_DIR` ou use `--store <PATH>` para outro arquivo. Os snapshots guardam o nome do relógio, nunca o endereço.

Enviar um quadro FitCloudPro e capturar respostas:

```bash
cargo run -p openblaze-cli -- send-frame --name "GTR 3 Pro" --cmd 07 --key 03 --value 02 --listen 3
```

Escrever bytes em hexadecimal:

```bash
cargo run -p openblaze-cli -- write --name "GTR 3 Pro" --data 010203
```

Iniciar o aplicativo desktop:

```bash
cargo run -p openblaze-gui
```

Conecte ao relógio e pressione `Sync Health` para ler o pedômetro, salvar um snapshot e mostrar os passos, a distância, as calorias e a quantidade de snapshots salvos. O aplicativo desktop usa o mesmo caminho de histórico de saúde que a CLI; defina `OPENBLAZE_DATA_DIR` antes de iniciá-lo para usar outro diretório.

### Primeira execução

1. Pressione `Scan` e aguarde os dispositivos BLE próximos.
2. Selecione o relógio na lista.
3. Pressione `Connect` para carregar o perfil GATT.

### Opções

- **scan**: descobre periféricos BLE. Use `--name` para procurar parte de um nome, `--address` para procurar parte de um endereço e `--min-rssi` para ocultar sinais fracos.
- **inspect**: conecta a um dispositivo e mostra o perfil GATT. Escolha o dispositivo com `--address` ou `--name`.
- **read**: lê uma característica com `--characteristic`, ou todas as características com leitura com `--all-readable`. Mostra hex, uma prévia UTF-8 imprimível e os passos decodificados para `0xFEA1`. Valores sensíveis (`0xFFD2`, `0xFEC9`) são omitidos em uma leitura de todas, a menos que `--include-sensitive` seja usado.
- **monitor**: assina uma característica, por padrão `0000ff03-0000-1000-8000-00805f9b34fb`, e processa notificações ao vivo. Mostra pacotes brutos, quadros FitCloudPro L1/L2 decodificados e eventos do relógio por `--duration` segundos. Use `--ack` para confirmar quadros de dados decodificados e `--control-desktop` para aplicar eventos de mídia e encontrar telefone no desktop. `--control-desktop` também confirma automaticamente, e números de sequência repetidos são confirmados sem repetir a ação no desktop.
- **sync-health**: conecta a um relógio, lê o pedômetro em `0xFEA1`, salva um snapshot com o timestamp Unix atual e mostra a leitura e a diferença de passos. Use `--store` para escolher o arquivo do histórico e `--json` para saída JSON.
- **health-summary**: mostra a quantidade de snapshots, as leituras mais recente e anterior, a diferença de passos e o pico de passos do histórico local. Use `--store` e `--json` para escolher o arquivo e o formato de saída.
- **export-health**: exporta o histórico como CSV ou JSON com `--format`, para stdout ou para o caminho em `--output`. Use `--store` para escolher o arquivo do histórico.
- **send-frame**: monta um pacote L2 FitCloudPro a partir de `--cmd`, `--key` e `--value`, envolve em um quadro L1 com CRC-16/ARC e escreve no canal de comandos. Use `--listen` para capturar respostas e `--ack` para confirmá-las.
- **write**: envia `--data` em hex para uma característica, por padrão `0000ff02-0000-1000-8000-00805f9b34fb`. Use `--without-response` para forçar escrita sem resposta e `--listen` para capturar respostas. O comando recusa características de OTA e DFU, a menos que `--allow-unsafe` seja usado.
- **--json**: mostra o resultado em JSON em vez de texto.
- **--timeout**: define a duração da busca em segundos.
- **--include-sensitive**: inclui valores de endereço de dispositivo em uma leitura de todas.
- **--control-desktop**: aplica eventos de mídia e encontrar telefone do relógio no desktop durante o `monitor`.
- **--store**: define o arquivo do histórico de saúde para `sync-health`, `health-summary` e `export-health`.
- **OPENBLAZE_DATA_DIR**: define o diretório usado pelo caminho padrão `health.jsonl`.
- **OPENBLAZE_LOG**: define o filtro de log, por exemplo `OPENBLAZE_LOG=debug`.
- **Aplicativo desktop**: busca, conecta, mostra nomes GATT e eventos de mídia nomeados, oculta valores sensíveis, monitora quadros FitCloudPro decodificados, confirma quadros de dados, ignora eventos retransmitidos, sincroniza snapshots do pedômetro com `Sync Health`, mostra um alerta de Find Phone e tem um controle opcional de mídia do desktop.

## Estrutura do projeto

```text
OpenBlaze/
├── crates/
│   ├── openblaze-core/   # modelos, enquadramento do protocolo, trait de transporte
│   ├── openblaze-cli/    # comandos scan, inspect, read, monitor, write e send-frame
│   └── openblaze-gui/    # aplicativo desktop
├── docs/                 # arquitetura, notas do protocolo, estado
├── AGENTS.md             # convenções do projeto
└── README.md
```

## Como funciona

O `openblaze-core` mantém os modelos de dispositivo, o codec FitCloudPro L1/L2, o cliente de sessão e o trait `BleTransport`. O trait esconde a pilha BLE da plataforma, então os testes usam um mock determinístico. O `openblaze-core` também fornece a implementação com `btleplug` atrás da feature `ble`. O `openblaze-cli` e o `openblaze-gui` usam a mesma API, então a busca, a inspeção e a decodificação de quadros funcionam do mesmo jeito nos dois.

O dump GATT é a base do trabalho de protocolo. Ele mostra quais serviços o relógio expõe, quais características aceitam escrita e quais enviam notificações. O monitor remonta o cabeçalho L1 de 8 bytes e o payload L2 a partir de notificações BLE separadas.

## Solução de problemas

- **Nenhum adaptador Bluetooth encontrado**: verifique se o Bluetooth está ativo e se o adaptador suporta BLE. No Linux, confirme que o `bluetooth.service` está em execução.
- **A compilação falha no Linux com um erro de D-Bus**: instale os cabeçalhos de desenvolvimento listados nos requisitos.
- **O relógio não aparece**: aproxime o relógio do computador, acenda a tela e procure de novo.

## Contribuição

Encontrou um problema ou tem uma ideia? Abra uma [issue](https://github.com/Leandro-74/OpenBlaze/issues) ou envie um pull request. Dumps GATT de outros modelos FitCloudPro são bem-vindos.

## Licença

Este projeto usa a licença MIT. Veja o arquivo [LICENSE](LICENSE) para os detalhes.
