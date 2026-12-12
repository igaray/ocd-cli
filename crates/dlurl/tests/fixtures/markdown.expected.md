# Title with `code` and *emphasis*



Intro paragraph with a [link](https://example.com/a?x=1&y=2), **bold** and inline ``let x = `y`;`` code.

Edge inline code: `` ` ``, `  padded  `, ``` samp ``two`` ```, `a|b`.



## Lists



- One
- Two
  - Nested \* star
  - Nested `* code`

1. First
2. Second

\* not a bullet in source



### Code blocks




````rust
fn main() {
    let s = "```";

    println!("{s}");
}
````




```sql
select *
from t
where a < b;
```




```python
print("no trailing newline")
```




```html-basic
<script>alert(1)</script>
```




```
ignored language
```




```
plain
  indented
* star line
```




#### Tables




| A | B |  |
| --- | --- | --- |
| 1 | x \| y | extra |
| line  <br>break |  |  |




<table><tbody><tr><td colspan="2">merged</td></tr><tr><td>a</td><td>b</td></tr></tbody></table>




<table><caption>Captioned</caption><tbody><tr><td>a</td></tr></tbody></table>




<table><tbody><tr><td><code>code cell</code></td></tr></tbody></table>


<table></table>


##### Math



Inline $a_b < c$ and display:



$$\sum_{i=0}^n i$$



KaTeX $x^2$ inline.



$$E = mc^2$$




$$y_1$$


<math><mi>unknown</mi></math>
<mjx-container><svg></svg></mjx-container>


###### Media




![Media poster](<https://example.com/p.jpg>)

[video](<https://example.com/v.mp4>)

Fallback [download](https://example.com/v.mp4)




[audio](<https://example.com/a.mp3>)




<video></video>
---

>
>
> Quoted `code`
>
>



## Heading with $z$ and \* star



Last paragraph.
