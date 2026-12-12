"""Generate the three frozen structured HTML workloads."""
from pathlib import Path


def main():
    data = Path(__file__).with_name("data")
    data.mkdir(exist_ok=True)
    for count in (100, 1_000, 10_000):
        with (data / f"structured-{count}.html").open("w", encoding="utf-8", newline="\n") as stream:
            stream.write("<!doctype html><html><head><meta charset=utf-8></head><body>\n")
            for number in range(count):
                stream.write(
                    f'<article><h2>Entry {number:05}</h2><p>Visible &amp; measured '
                    f'<strong>text {number % 53}</strong>. '
                    '<img alt="Photo of a tree" src="/thumbnail.png">'
                    '<span hidden>excluded <i>metadata</i></span></p></article>\n'
                )
            stream.write("</body></html>\n")


if __name__ == "__main__":
    main()

