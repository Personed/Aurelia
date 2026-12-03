# Interface gráfica Rust-first para Aurelia

## Intento

Entregar uma aplicação desktop gráfica para o Aurelia que permita entrar na conta Steam, consultar a biblioteca, filtrar jogos, instalar ou atualizar jogos e iniciar uma sessão. O Aurelia continua sendo implementado principalmente em Rust. O SpaceTheme for Steam fornecido pelo usuário é a implementação de tema a incorporar, incluindo os arquivos CSS originais e sua licença MIT.

## Critérios de conclusão

A meta do Codex só poderá ser concluída quando uma nova release pública do Aurelia estiver disponível para Windows, incluir os executáveis GUI e CLI e toda a pasta de assets do tema, passar pelos smoke checks Windows de assets e inicialização, e abrir na tela de login com a biblioteca acessível após a autenticação. A release poderá ser identificada como pré-lançamento.

## Aproximações consideradas

1. Dioxus Desktop usa componentes e estado escritos em Rust, com uma WebView para renderizar CSS. É o caminho escolhido porque suporta os arquivos CSS fornecidos e mantém a lógica de interface em Rust.
2. egui ou iced criaria uma interface inteiramente nativa, mas exigiria reimplementar os estilos do SpaceTheme fora de CSS.
3. Tauri com interface em JavaScript usaria CSS com facilidade, mas aumentaria a quantidade de código da interface fora de Rust.

## Arquitetura escolhida

Adicionar um segundo binário Rust chamado `aurelia-gui` ao pacote existente. O frontend usa Dioxus Desktop. Um pequeno adaptador Rust chama o executável `aurelia` que acompanha a GUI e lê seus resultados JSON/NDJSON. Ele consulta `login --health` para escolher entre a tela de entrada e a biblioteca e reutiliza a sessão, o daemon, a autenticação e os fluxos já existentes do CLI.

Empacotar em `assets/spacetheme/css/` os arquivos CSS do tema em uma revisão fixada, junto com a licença MIT e a atribuição de origem. Carregar os estilos originais na WebView e usar suas variáveis de tema no DOM da GUI. Como os seletores principais do tema apontam para elementos internos do Steam, acrescentar um CSS adaptador Aurelia que os associa aos componentes da interface. Não incorporar o JavaScript de personalização que depende dos detalhes internos do processo Steam.

## Escopo da primeira versão

- Tela inicial dedicada ao login QR Steam do Aurelia, com carregamento, QR, aprovação, cancelamento e recuperação de erros.
- Página de biblioteca após a entrada, com busca, filtro de instalados, detalhes, estados de carregamento, erro e vazio.
- Cartões de jogos com capa, estado de instalação, disponibilidade de atualização e seleção de jogo.
- Ações para instalar, atualizar, executar e cancelar operações em andamento, com progresso JSON/NDJSON.
- Pacote Windows que contém `aurelia-gui.exe`, `aurelia.exe`, a pasta `assets/` completa e licenças.

## Fora do escopo inicial

Comprar jogos, reproduzir todas as páginas do cliente Steam, personalizar todas as funções do tema, ou substituir a interface CLI existente.

## Restrições

- Usar Rust como linguagem dos componentes e da lógica da GUI.
- Preservar a compatibilidade da CLI existente.
- Usar o SpaceTheme fornecido pelo usuário e manter seus avisos de copyright e licença.
- Fixar a revisão inicial do SpaceTheme em `a4a32ec19c6597cb739cbf347bd33bf5451cb47a`.
- Construir o artefato Windows em runner Windows nativo da CI.
- Publicar o pacote de GUI em release GitHub pública identificada como pré-lançamento até que exista uma release estável.

## Decisões deixadas para implementação

Usar Dioxus `0.7.3`, estabelecer o contrato de leitura da saída da CLI, cobrir eventos de autenticação e progresso, e formatar o arquivo zip com os dois executáveis e as informações de licença. Esses detalhes podem ser refinados sem alterar os objetivos acima.
