设\
\
\\\\[ I(m,n)=\int \cos^m x\sin^n x\\\\,dx \\\\]\
\
我们利用\*\*分部积分法\*\*，分别推导两个递推公式：一个降低 \\\\(m\\\\)，一个降低 \\\\(n\\\\)。\
\
\## \*\*一、降低&#x20;\*\*\\\\(m\\\\)\*\*&#x20;的递推公式\*\*\
\
原式：\
\
\\\\[ I(m,n)=\int\cos^m x\sin^n x\\\\,dx \\\\]\
\
进行如下拆分：\
\
\\\\[ =\int\cos^{m-1}x\sin^n x\cos x\\\\,dx \\\\]\
\
令\
\
\\\\[ \begin{cases} u=\cos^{m-1}x\\\\\ dv=\sin^n x\cos x\\\\,dx \end{cases} \\\\]\
\
则\
\
\\\\[ \begin{cases} du=-(m-1)\cos^{m-2}x\sin x\\\\,dx\\\\\ v=\dfrac{\sin^{n+1}x}{n+1} \end{cases} \\\\]\
\
根据分部积分公式：\
\
\\\\(\int u\\\\,dv = uv - \int v\\\\,du\\\\)\
\
Product rule for derivatives\
\
\\\\(d(uv)=u\\\\,dv+v\\\\,du\\\\)\
\
\\\\(d(uv)=u\\\\,dv+v\\\\,du\\\\)\
\
\\\\(d(uv)-v\\\\,du=u\\\\,dv\\\\)\
\
\\\\(\begin{aligned}d(uv)-v\\\\,du\\\\\\\\={}&u\\\\,dv\end{aligned}\\\\)\
\
\\\\(\int\left(d(uv)-v\\\\,du\right)=\int u\\\\,dv\\\\)\
\
\\\\(\begin{aligned}\int(d(uv)-v\\\\,du)\\\\\\\\={}&\int u\\\\,dv\end{aligned}\\\\)\
\
\\\\(\int d(uv)-\int v\\\\,du=\int u\\\\,dv\\\\)\
\
\\\\(\begin{aligned}\int d(uv)-\int v\\\\,du\\\\\\\\={}&\int u\\\\,dv\end{aligned}\\\\)\
\
\\\\(uv-\int v\\\\,du=\int u\\\\,dv\\\\)\
