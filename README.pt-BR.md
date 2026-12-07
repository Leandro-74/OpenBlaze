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
- Monitorar notificações em hex por um período definido.
- Escrever dados hex com proteção contra escritas acidentais em OTA e DFU.
- Exportar resultados em JSON.
- Montar mensagens FitCloudPro com uma camada de protocolo pura coberta por testes unitários.
- Explorar dispositivos em um aplicativo desktop feito com `iced`, com nomes GATT conhecidos e botões para ler características com leitura.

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

Monitorar notificações por dez segundos:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10
```

Escrever bytes em hexadecimal:

```bash
cargo run -p openblaze-cli -- write --name "GTR 3 Pro" --data 010203
```

Iniciar o aplicativo desktop:

```bash
cargo run -p openblaze-gui
```

### Primeira execução

1. Pressione `Scan` e aguarde os dispositivos BLE próximos.
2. Selecione o relógio na lista.
3. Pressione `Connect` para carregar o perfil GATT.

### Opções

- **scan**: descobre periféricos BLE. Use `--name` para procurar parte de um nome, `--address` para procurar parte de um endereço e `--min-rssi` para ocultar sinais fracos.
- **inspect**: conecta a um dispositivo e mostra o perfil GATT. Escolha o dispositivo com `--address` ou `--name`.
- **read**: lê uma característica com `--characteristic`, ou todas as características com leitura com `--all-readable`. Mostra hex, uma prévia UTF-8 imprimível e os passos decodificados para `0xFEA1`.
- **monitor**: assina uma característica, por padrão `0000ff03-0000-1000-8000-00805f9b34fb`, e mostra os pacotes em hex por `--duration` segundos.
- **write**: envia `--data` em hex para uma característica, por padrão `0000ff02-0000-1000-8000-00805f9b34fb`. Use `--without-response` para forçar escrita sem resposta e `--listen` para capturar respostas. O comando recusa características de OTA e DFU, a menos que `--allow-unsafe` seja usado.
- **--json**: mostra o resultado em JSON em vez de texto.
- **--timeout**: define a duração da busca em segundos.
- **OPENBLAZE_LOG**: define o filtro de log, por exemplo `OPENBLAZE_LOG=debug`.
- **Aplicativo desktop**: busca, conecta, mostra nomes GATT conhecidos e lê características com leitura.

## Estrutura do projeto

```text
OpenBlaze/
├── crates/
│   ├── openblaze-core/   # modelos, enquadramento do protocolo, trait de transporte
│   ├── openblaze-cli/    # comandos scan, inspect, read, monitor e write
│   └── openblaze-gui/    # aplicativo desktop
├── docs/                 # arquitetura, notas do protocolo, estado
├── AGENTS.md             # convenções do projeto
└── README.md
```

## Como funciona

O `openblaze-core` mantém os modelos de dispositivo, o codec de quadros FitCloudPro e o trait `BleTransport`. O trait esconde a pilha BLE da plataforma, então os testes usam um mock determinístico. O `openblaze-core` também fornece a implementação com `btleplug` atrás da feature `ble`. O `openblaze-cli` e o `openblaze-gui` usam a mesma API, então a busca e a inspeção funcionam do mesmo jeito nos dois.

O dump GATT é a base do trabalho de protocolo. Ele mostra quais serviços o relógio expõe, quais características aceitam escrita e quais enviam notificações.

## Solução de problemas

- **Nenhum adaptador Bluetooth encontrado**: verifique se o Bluetooth está ativo e se o adaptador suporta BLE. No Linux, confirme que o `bluetooth.service` está em execução.
- **A compilação falha no Linux com um erro de D-Bus**: instale os cabeçalhos de desenvolvimento listados nos requisitos.
- **O relógio não aparece**: aproxime o relógio do computador, acenda a tela e procure de novo.

## Contribuição

Encontrou um problema ou tem uma ideia? Abra uma [issue](https://github.com/Leandro-74/OpenBlaze/issues) ou envie um pull request. Dumps GATT de outros modelos FitCloudPro são bem-vindos.

## Licença

Este projeto usa a licença MIT. Veja o arquivo [LICENSE](LICENSE) para os detalhes.
