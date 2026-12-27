#include <notify.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>
#include <pthread.h>
#include <sys/wait.h>
#include <stdatomic.h>
static atomic_int go;
static void*first(void*x){(void)x;while(!go);notify_is_valid_token(0);return 0;}
int main(int c,char**v){(void)c;int fix=atoi(v[1]),n=atoi(v[2]),dead=0;
 for(int i=0;i<n;i++){ /* each round is a fresh program image: globals start untouched */
  pid_t r=fork(); if(!r){char a[2]={(char)('0'+fix),0},s[16];sprintf(s,"%d",i%200);execl(v[0],v[0],a,"0",s,(char*)0);_exit(3);}
  if(n==0)break; int s;waitpid(r,&s,0); if(!WIFEXITED(s)||WEXITSTATUS(s))dead++; }
 if(n==0){ pthread_t t;pthread_create(&t,0,first,0);usleep(200);go=1; for(volatile int k=atoi(v[3])*4;k>0;k--);
  if(fix)notify_is_valid_token(0);
  pid_t p=fork(); if(!p)_exit(0); int s;waitpid(p,&s,0);_exit(WIFSIGNALED(s)?1:0);}
 printf("fix=%d rounds=%d children killed=%d\n",fix,n,dead);}
