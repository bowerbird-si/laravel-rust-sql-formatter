<?php

// Runs every case in ../cases/*.json through doctrine/sql-formatter 1.5.4 and
// writes deterministic fixture files to ../fixtures/<group>.json with provenance.

declare(strict_types=1);

date_default_timezone_set('UTC');

require __DIR__ . '/vendor/autoload.php';

use Doctrine\SqlFormatter\CliHighlighter;
use Doctrine\SqlFormatter\Highlighter;
use Doctrine\SqlFormatter\HtmlHighlighter;
use Doctrine\SqlFormatter\NullHighlighter;
use Doctrine\SqlFormatter\SqlFormatter;
use Doctrine\SqlFormatter\Token;
use Doctrine\SqlFormatter\Tokenizer;

$casesDir = dirname(__DIR__) . '/cases';
$outDir = dirname(__DIR__) . '/fixtures';
@mkdir($outDir, 0o755, true);

$installed = json_decode(
    (string) file_get_contents(__DIR__ . '/vendor/composer/installed.json'),
    true,
    flags: JSON_THROW_ON_ERROR,
);
$versions = [];
foreach ($installed['packages'] ?? $installed as $package) {
    $versions[$package['name']] = $package['version'];
}
ksort($versions);

$tokenTypeNames = [
    Token::TOKEN_TYPE_WHITESPACE => 'whitespace',
    Token::TOKEN_TYPE_WORD => 'word',
    Token::TOKEN_TYPE_QUOTE => 'quote',
    Token::TOKEN_TYPE_BACKTICK_QUOTE => 'backtick_quote',
    Token::TOKEN_TYPE_RESERVED => 'reserved',
    Token::TOKEN_TYPE_RESERVED_TOPLEVEL => 'reserved_toplevel',
    Token::TOKEN_TYPE_RESERVED_NEWLINE => 'reserved_newline',
    Token::TOKEN_TYPE_BOUNDARY => 'boundary',
    Token::TOKEN_TYPE_COMMENT => 'comment',
    Token::TOKEN_TYPE_BLOCK_COMMENT => 'block_comment',
    Token::TOKEN_TYPE_NUMBER => 'number',
    Token::TOKEN_TYPE_VARIABLE => 'variable',
];

$caseFiles = glob($casesDir . '/*.json') ?: [];
sort($caseFiles);

foreach ($caseFiles as $file) {
    $group = basename($file, '.json');
    $doc = json_decode((string) file_get_contents($file), true, flags: JSON_THROW_ON_ERROR);
    // A case may say which exception PHP itself throws (`expects`); the fixture records it instead of output.
    $out = [];
    foreach ($doc['cases'] as $case) {
        $entry = [
            'id' => $case['id'],
            'fn' => $case['fn'],
            'args' => $case['args'] ?? [],
            'out' => runCase($case, $tokenTypeNames),
        ];
        $out[] = $entry;
    }

    $fixture = [
        'generated_by' => [
            'generator' => 'conformance/php/generate.php',
            'format_version' => 1,
            'php' => PHP_VERSION,
            'packages' => $versions,
        ],
        'group' => $group,
        'cases' => $out,
    ];

    file_put_contents(
        "$outDir/$group.json",
        json_encode($fixture, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n",
    );
}

/**
 * @param array<string, mixed> $case
 * @param array<int, string>   $tokenTypeNames
 *
 * @return array<string, mixed>
 */
function runCase(array $case, array $tokenTypeNames): array
{
    try {
        return runUnguarded($case, $tokenTypeNames);
    } catch (Throwable $e) {
        if (($case['expects'] ?? null) === get_class($e)) {
            return ['exception' => get_class($e), 'message' => $e->getMessage()];
        }

        throw $e;
    }
}

/**
 * @param array<string, mixed> $case
 * @param array<int, string>   $tokenTypeNames
 *
 * @return array<string, mixed>
 */
function runUnguarded(array $case, array $tokenTypeNames): array
{
    $fn = $case['fn'];
    $args = $case['args'] ?? [];

    return match ($fn) {
        'tokenizer.tokenize' => runTokenize($args, $tokenTypeNames),
        'token.methods' => runTokenMethods($args),
        'cursor.navigation' => runCursorNavigation($args, $tokenTypeNames),
        'formatter.format' => runFormat($args),
        'formatter.highlight' => runHighlight($args),
        'formatter.compress' => runCompress($args),
        'highlighter.html' => runHtmlHighlighter($args),
        'highlighter.cli' => runCliHighlighter($args),
        'highlighter.null' => runNullHighlighter($args),
        default => throw new InvalidArgumentException("Unknown conformance function: $fn"),
    };
}

/** @param array<string, mixed> $args */
function resolveSqlInput(array $args): string
{
    if (isset($args['sql_hex'])) {
        $decoded = hex2bin((string) $args['sql_hex']);
        if ($decoded === false) {
            throw new InvalidArgumentException('Invalid sql_hex input');
        }
        return $decoded;
    }

    return (string) ($args['sql'] ?? '');
}

/** @param array<string, mixed> $args */
function buildHighlighter(array $args): Highlighter
{
    $kind = (string) ($args['highlighter'] ?? 'null');

    return match ($kind) {
        'null' => new NullHighlighter(),
        'html' => new HtmlHighlighter(
            (array) ($args['html_attributes'] ?? []),
            (bool) ($args['use_pre'] ?? true),
        ),
        'cli' => new CliHighlighter(
            (array) ($args['escape_sequences'] ?? []),
        ),
        default => throw new InvalidArgumentException("Unknown highlighter kind: $kind"),
    };
}

/**
 * @param array<string, mixed> $args
 * @param array<int, string>   $tokenTypeNames
 *
 * @return array<string, mixed>
 */
function runTokenize(array $args, array $tokenTypeNames): array
{
    $sql = resolveSqlInput($args);
    $cursor = (new Tokenizer())->tokenize($sql);
    $tokens = [];
    while (($token = $cursor->next()) !== null) {
        $tokens[] = [
            'type' => $token->type(),
            'type_name' => $tokenTypeNames[$token->type()],
            'value' => $token->value(),
        ];
    }

    return ['tokens' => $tokens];
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runTokenMethods(array $args): array
{
    $token = new Token((int) $args['type'], (string) $args['value']);
    $checkTypes = array_map(static fn ($t) => (int) $t, (array) ($args['check_types'] ?? []));
    $replaced = isset($args['with_value']) ? $token->withValue((string) $args['with_value']) : null;

    return [
        'type' => $token->type(),
        'value' => $token->value(),
        'is_of_type' => $token->isOfType(...$checkTypes),
        'has_extra_whitespace' => $token->hasExtraWhitespace(),
        'with_value' => $replaced !== null ? ['type' => $replaced->type(), 'value' => $replaced->value()] : null,
    ];
}

/**
 * @param array<string, mixed> $args
 * @param array<int, string>   $tokenTypeNames
 *
 * @return array<string, mixed>
 */
function runCursorNavigation(array $args, array $tokenTypeNames): array
{
    $sql = (string) ($args['sql'] ?? '');
    $cursor = (new Tokenizer())->tokenize($sql);
    $results = [];

    foreach ((array) ($args['ops'] ?? []) as $op) {
        $action = (string) $op['op'];
        $except = isset($op['except']) ? (int) $op['except'] : null;

        if ($action === 'next') {
            $tok = $cursor->next($except);
            $results[] = formatTokenOrNull($tok, $tokenTypeNames);
        } elseif ($action === 'previous') {
            $tok = $cursor->previous($except);
            $results[] = formatTokenOrNull($tok, $tokenTypeNames);
        } elseif ($action === 'sub_next') {
            $tok = $cursor->subCursor()->next($except);
            $results[] = formatTokenOrNull($tok, $tokenTypeNames);
        } elseif ($action === 'sub_previous') {
            $tok = $cursor->subCursor()->previous($except);
            $results[] = formatTokenOrNull($tok, $tokenTypeNames);
        } else {
            throw new InvalidArgumentException("Unknown cursor op: $action");
        }
    }

    return ['steps' => $results];
}

/**
 * @param array<int, string> $tokenTypeNames
 *
 * @return array<string, mixed>|null
 */
function formatTokenOrNull(?Token $tok, array $tokenTypeNames): ?array
{
    if ($tok === null) {
        return null;
    }

    return [
        'type' => $tok->type(),
        'type_name' => $tokenTypeNames[$tok->type()],
        'value' => $tok->value(),
    ];
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runFormat(array $args): array
{
    $sql = resolveSqlInput($args);
    $indent = (string) ($args['indent'] ?? '  ');
    $formatter = new SqlFormatter(buildHighlighter($args));
    $output = $formatter->format($sql, $indent);

    return encodeOutput($output, (bool) ($args['binary_output'] ?? false));
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runHighlight(array $args): array
{
    $sql = resolveSqlInput($args);
    $formatter = new SqlFormatter(buildHighlighter($args));
    $output = $formatter->highlight($sql);

    return encodeOutput($output, (bool) ($args['binary_output'] ?? false));
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runCompress(array $args): array
{
    $sql = resolveSqlInput($args);
    $formatter = new SqlFormatter(new NullHighlighter());
    $output = $formatter->compress($sql);

    return ['output' => $output];
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runHtmlHighlighter(array $args): array
{
    $hl = new HtmlHighlighter(
        (array) ($args['html_attributes'] ?? []),
        (bool) ($args['use_pre'] ?? true),
    );
    $method = (string) $args['method'];

    return match ($method) {
        'highlight_token' => encodeOutput(
            $hl->highlightToken((int) $args['type'], resolveValueInput($args)),
            (bool) ($args['binary_output'] ?? false),
        ),
        'attributes' => ['output' => $hl->attributes((int) $args['type'])],
        'highlight_error' => ['output' => $hl->highlightError((string) $args['value'])],
        'highlight_error_message' => ['output' => $hl->highlightErrorMessage((string) $args['value'])],
        'output' => ['output' => $hl->output((string) $args['value'])],
        default => throw new InvalidArgumentException("Unknown HtmlHighlighter method: $method"),
    };
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runCliHighlighter(array $args): array
{
    $hl = new CliHighlighter((array) ($args['escape_sequences'] ?? []));
    $method = (string) $args['method'];

    return match ($method) {
        'highlight_token' => ['output' => $hl->highlightToken((int) $args['type'], (string) $args['value'])],
        'highlight_error' => ['output' => $hl->highlightError((string) $args['value'])],
        'highlight_error_message' => ['output' => $hl->highlightErrorMessage((string) $args['value'])],
        'output' => ['output' => $hl->output((string) $args['value'])],
        default => throw new InvalidArgumentException("Unknown CliHighlighter method: $method"),
    };
}

/**
 * @param array<string, mixed> $args
 *
 * @return array<string, mixed>
 */
function runNullHighlighter(array $args): array
{
    $hl = new NullHighlighter();
    $method = (string) $args['method'];

    return match ($method) {
        'highlight_token' => ['output' => $hl->highlightToken((int) $args['type'], (string) $args['value'])],
        'highlight_error' => ['output' => $hl->highlightError((string) $args['value'])],
        'highlight_error_message' => ['output' => $hl->highlightErrorMessage((string) $args['value'])],
        'output' => ['output' => $hl->output((string) $args['value'])],
        default => throw new InvalidArgumentException("Unknown NullHighlighter method: $method"),
    };
}

/** @param array<string, mixed> $args */
function resolveValueInput(array $args): string
{
    if (isset($args['value_hex'])) {
        $decoded = hex2bin((string) $args['value_hex']);
        if ($decoded === false) {
            throw new InvalidArgumentException('Invalid value_hex input');
        }
        return $decoded;
    }

    return (string) ($args['value'] ?? '');
}

/** @return array<string, mixed> */
function encodeOutput(string $output, bool $binary): array
{
    if ($binary) {
        return ['output_hex' => bin2hex($output)];
    }

    return ['output' => $output];
}
