//! Tinta Office: European Portuguese help for the worksheet functions: only the entries of the
//! Brazilian tables (pt_functions.rs) whose wording differs in Portugal, by a rule-based
//! conversion; the rest fall back to pt_functions.rs. AI-made, not yet reviewed by a native
//! speaker. Sorted by the English, like the tables they override (lookups binary-search).

/// Function descriptions.
pub(super) const DESCRIPTIONS: &[(&str, &str)] = &[
    ("Accumulates an array into one value.", "Acumula uma matriz num único valor."),
    ("Adds the numbers in a field of the records that meet the criteria.", "Soma os números num campo dos registos que atendem aos critérios."),
    (
        "Approximate lookup in a sorted vector or the first row/column of an array.",
        "Pesquisa aproximada num vetor classificado ou na primeira linha/coluna de uma matriz.",
    ),
    (
        "Averages the numbers in a field of the records that meet the criteria.",
        "Calcula a média dos números num campo dos registos que atendem aos critérios.",
    ),
    ("Builds an array of random numbers in a range.", "Cria uma matriz de números aleatórios num intervalo."),
    ("Converts Roman numerals to a number.", "Converte algarismos romanos num número."),
    ("Converts a date written as text into a date serial number.", "Converte uma data escrita como texto num número de série de data."),
    ("Converts a fractional price notation to a decimal number.", "Converte uma notação de preço fracionária num número decimal."),
    ("Converts a number to Roman numerals in one of five styles.", "Converte um número em algarismos romanos num de cinco estilos."),
    ("Converts a time written as text into a fraction of a day.", "Converte uma hora escrita como texto numa fração de dia."),
    ("Converts text that looks like a number, date or time into a number.", "Converte texto que parece um número, uma data ou uma hora num número."),
    (
        "Counts days between two dates on a 360-day year (US or European method).",
        "Conta os dias entre duas datas num ano de 360 dias (método americano ou europeu).",
    ),
    ("Counts empty cells and empty text in a range.", "Conta células vazias e textos vazios num intervalo."),
    (
        "Counts non-blank cells in a field of the matching records (or the matching records).",
        "Conta as células não vazias num campo dos registos correspondentes (ou os registos correspondentes).",
    ),
    (
        "Counts numeric cells in a field of the matching records (or the matching records).",
        "Conta as células numéricas num campo dos registos correspondentes (ou os registos correspondentes).",
    ),
    ("Counts the columns in an array or range.", "Conta as colunas numa matriz ou intervalo."),
    ("Counts the rows in an array or range.", "Conta as linhas numa matriz ou intervalo."),
    ("Fixed-declining-balance depreciation for a period.", "Depreciação por saldo decrescente fixo num período."),
    (
        "Flattens an array into a single column, optionally skipping blanks or errors.",
        "Converte uma matriz numa única coluna, opcionalmente ignorando células em branco ou erros.",
    ),
    (
        "Flattens an array into a single row, optionally skipping blanks or errors.",
        "Converte uma matriz numa única linha, opcionalmente ignorando células em branco ou erros.",
    ),
    ("Harmonic mean of positive numbers.", "Média harmónica de números positivos."),
    (
        "Interest paid in a period of a loan with even principal payments.",
        "Juros pagos num período de um empréstimo com pagamentos de principal uniformes.",
    ),
    ("Joins several text values into one.", "Une vários valores de texto num só."),
    ("Largest number in a field of the matching records.", "Maior número num campo dos registos correspondentes."),
    ("Length of the repeating pattern detected in a time series.", "Comprimento do padrão repetitivo detetado numa série temporal."),
    ("Logarithm to the given base (10 by default).", "Logaritmo na base especificada (10 por predefinição)."),
    ("Multiplies the numbers in a field of the matching records.", "Multiplica os números num campo dos registos correspondentes."),
    ("Number of areas in a reference.", "Número de áreas numa referência."),
    ("Number of sheets.", "Número de folhas."),
    ("Percent-encodes text for use in a URL.", "Codifica o texto com porcentagem para uso numa URL."),
    ("Picks a value from the list by its position.", "Escolhe um valor da lista pela sua posição."),
    ("Population standard deviation of a field over the matching records.", "Desvio padrão da população de um campo nos registos correspondentes."),
    ("Population variance of a field over the matching records.", "Variância da população de um campo nos registos correspondentes."),
    ("Probability of a number of successes falling in a range.", "Probabilidade de um número de sucessos estar num intervalo."),
    ("Rank of a number within a list.", "Posição de um número numa lista."),
    ("Rank of a number within a list; ties get the average rank.", "Posição de um número numa lista; empates recebem a posição média."),
    ("Rank of a number within a list; ties share the top rank.", "Posição de um número numa lista; empates compartilham a posição mais alta."),
    ("Reads text in a given base as a number.", "Lê um texto numa determinada base como um número."),
    ("Removes non-printable control characters from text.", "Remove do texto os caracteres de controlo não imprimíveis."),
    ("Returns the 1-based position of a value in a row or column.", "Retorna a posição de um valor numa linha ou coluna, começando em 1."),
    ("Returns the Unicode code point of the first character of a text.", "Retorna o ponto de código Unicode do primeiro carácter de um texto."),
    ("Returns the Windows-1252 code of the first character of a text.", "Retorna o código Windows-1252 do primeiro carácter de um texto."),
    ("Returns the character for a Unicode code point.", "Retorna o carácter de um ponto de código Unicode."),
    (
        "Returns the character for a code from the Windows-1252 character set.",
        "Retorna o carácter de um código do conjunto de caracteres Windows-1252.",
    ),
    ("Returns the field value of the single record that meets the criteria.", "Retorna o valor do campo do único registo que atende aos critérios."),
    (
        "Returns the position of a value in a row or column with flexible match and search modes.",
        "Retorna a posição de um valor numa linha ou coluna com modos de correspondência e pesquisa flexíveis.",
    ),
    ("Sample standard deviation of a field over the matching records.", "Desvio padrão da amostra de um campo nos registos correspondentes."),
    ("Sample variance of a field over the matching records.", "Variância da amostra de um campo nos registos correspondentes."),
    ("Sheet number.", "Número da folha."),
    ("Smallest number in a field of the matching records.", "Menor número num campo dos registos correspondentes."),
    (
        "Sorts the rows (or columns) of an array by one or more of its columns.",
        "Classifica as linhas (ou colunas) de uma matriz por uma ou mais das suas colunas.",
    ),
    (
        "Splits text into a grid of columns and rows at the given delimiters.",
        "Divide o texto numa grelha de colunas e linhas nos delimitadores especificados.",
    ),
    ("Standard error of predicted y values in a regression.", "Erro padrão dos valores y previstos numa regressão."),
    ("Sum-of-years'-digits depreciation for a period.", "Depreciação pela soma dos dígitos dos anos num período."),
    ("The k-th largest number in a data set.", "O k-ésimo maior número num conjunto de dados."),
];

/// Argument names.
pub(super) const ARGUMENTS: &[(&str, &str)] = &[("sheet_text", "texto_folha")];
